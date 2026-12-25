//! The HTTP server for phones, browsers and other programs, which the code calls "the door". It serves the app's page,
//! the files and a feed for podcast apps. Everything except the empty page needs a key.

use crate::api::{self, From};
use crate::types::*;
use crate::{Core, feed};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::net::{Ipv4Addr, UdpSocket};
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

/// The longest request that the door reads. The app's own are shorter.
const LONGEST: u64 = 20_000_000;

/// Reads the files of the page. They are inside the app with Tauri, and in a folder on a server.
pub type Pages = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// Someone with a key, and the core that the key opens.
#[derive(Clone)]
pub struct Guest {
    pub key: String,
    pub core: Arc<Core>,
}

/// What a key gives access to. The one for files goes in the addresses that players and podcast apps use, and can't change anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Access {
    All,
    Files,
}

pub struct Door {
    server: Arc<Server>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Door {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Takes the port, with some retries because the previous door may still be closing.
fn listen(host: Ipv4Addr, port: u16) -> Result<Server, String> {
    let mut tries = 0;
    loop {
        match Server::http((host, port)) {
            Ok(server) => return Ok(server),
            Err(error) if tries >= 10 => return Err(error.to_string()),
            Err(_) => tries += 1,
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

impl Door {
    /// Opens the door. It closes when the value is dropped.
    pub fn open(port: u16, network: bool, guests: Vec<Guest>, pages: Pages) -> Result<Self, String> {
        let host = if network { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
        let server = Arc::new(listen(host, port)?);
        let guests = Arc::new(guests);
        let listening = server.clone();
        let thread = std::thread::spawn(move || {
            while let Ok(request) = listening.recv() {
                let (guests, pages) = (guests.clone(), pages.clone());
                std::thread::spawn(move || answer(request, &guests, &pages));
            }
        });
        Ok(Self { server, thread: Some(thread) })
    }

    pub fn port(&self) -> u16 {
        self.server.server_addr().to_ip().map_or(0, |address| address.port())
    }
}

fn origin(remote: &Remote) -> String {
    let host = if remote.network { own_address().unwrap_or(Ipv4Addr::LOCALHOST) } else { Ipv4Addr::LOCALHOST };
    format!("http://{host}:{}", remote.port)
}

/// The address of the page, with its key after the "#". Browsers don't send that part to anyone.
pub fn address(remote: &Remote) -> String {
    format!("{}/#key={}", origin(remote), remote.key)
}

/// The address that a podcast app takes. Its key opens files and nothing else.
pub fn feed_address(remote: &Remote, id: &str) -> String {
    format!("{}/feed/{id}.xml?key={}", origin(remote), files_key(&remote.key))
}

/// This computer's address on its network. It asks the system which interface it would use, and sends no data.
fn own_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(address) => Some(address),
        std::net::IpAddr::V6(_) => None,
    }
}

pub fn new_key() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// The key that only opens files. It's a hash of the main key, which can't be worked out from it.
pub fn files_key(key: &str) -> String {
    digest(&format!("files:{key}"))[..32].into()
}

fn digest(text: &str) -> String {
    Sha256::digest(text).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Compares the digests, so the time it takes says nothing about the key.
fn same(a: &str, b: &str) -> bool {
    digest(a) == digest(b)
}

fn who<'a>(guests: &'a [Guest], key: &str) -> Option<(&'a Guest, Access)> {
    guests.iter().filter(|guest| !guest.key.is_empty()).find_map(|guest| {
        if same(&guest.key, key) {
            Some((guest, Access::All))
        } else if same(&files_key(&guest.key), key) {
            Some((guest, Access::Files))
        } else {
            None
        }
    })
}

type Answer = Response<Box<dyn Read + Send>>;

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).unwrap_or_else(|()| Header::from_bytes("X-Skipped", name).expect("a plain header"))
}

fn bytes(status: u16, kind: &str, body: Vec<u8>) -> Answer {
    let length = body.len();
    Response::new(StatusCode(status), vec![header("Content-Type", kind), header("Cache-Control", "no-store")], Box::new(std::io::Cursor::new(body)), Some(length), None)
}

fn data(status: u16, value: &Value) -> Answer {
    bytes(status, "application/json", value.to_string().into_bytes())
}

fn said(status: u16, text: &str) -> Answer {
    data(status, &json!(text))
}

fn answer(mut request: Request, guests: &[Guest], pages: &Pages) {
    let address = request.url().to_string();
    let (path, query) = address.split_once('?').unwrap_or((&address, ""));
    let query: Vec<(String, String)> = query.split('&').filter_map(|pair| pair.split_once('=')).map(|(name, value)| (name.into(), decode(value))).collect();
    let find = |name: &str| query.iter().find(|(one, _)| one == name).map(|(_, value)| value.as_str());
    let sent = |name: &str| request.headers().iter().find(|header| header.field.to_string().eq_ignore_ascii_case(name)).map(|header| header.value.to_string());
    let bearer = sent("Authorization").and_then(|value| value.strip_prefix("Bearer ").map(str::to_string));
    let range = sent("Range");
    let host = sent("Host").unwrap_or_default();
    let known = bearer.as_deref().and_then(|key| who(guests, key)).filter(|(_, access)| *access == Access::All).map(|(guest, _)| guest);
    let (area, rest) = path.trim_start_matches('/').split_once('/').unwrap_or((path.trim_start_matches('/'), ""));

    let answer = match (request.method().clone(), area) {
        // These calls need the key in a header, which a page from another site can't add.
        (Method::Post, "api" | "add") => match known {
            None => said(401, "That key isn't valid"),
            Some(guest) => match body(&mut request) {
                Err(why) => said(400, why),
                Ok(text) if area == "add" => add(&guest.core, &text),
                Ok(_) if rest == "files_key" => said(200, &files_key(&guest.key)),
                Ok(text) => match api::call(&guest.core, From::Guest, rest, serde_json::from_str(&text).unwrap_or_default()) {
                    Ok(value) => data(200, &value),
                    Err(value) => data(422, &value),
                },
            },
        },
        (Method::Get, "api") if rest == "changes" => match known {
            None => said(401, "That key isn't valid"),
            Some(guest) => data(200, &guest.core.changes(find("since").and_then(|since| since.parse().ok()).unwrap_or(0))),
        },
        (Method::Get | Method::Head, "file" | "cover" | "feed") => match find("key").and_then(|key| who(guests, key)) {
            None => said(401, "That key isn't valid"),
            Some((guest, _)) => {
                // Some players need a file extension in the address.
                let id = rest.split('.').next().unwrap_or_default();
                match area {
                    "feed" => feed::write(&guest.core, id, &format!("http://{host}"), &files_key(&guest.key)).map_or_else(|| said(404, "Nothing here"), |xml| bytes(200, "application/rss+xml; charset=utf-8", xml.into_bytes())),
                    _ => guest.core.library().iter().find(|item| item.id == id).and_then(|item| if area == "file" { Some(item.path.clone()) } else { item.thumbnail.clone() }).map_or_else(|| said(404, "Nothing here"), |path| file(Path::new(&path), range.as_deref())),
                }
            }
        },
        (Method::Get | Method::Head, _) => page(path, pages),
        _ => said(405, "Method not allowed"),
    };
    let _ = request.respond(answer);
}

/// Reads the body of a request.
fn body(request: &mut Request) -> Result<String, &'static str> {
    let mut text = String::new();
    let read = request.as_reader().take(LONGEST + 1).read_to_string(&mut text);
    match read {
        Ok(length) if length as u64 <= LONGEST => Ok(text),
        Ok(_) => Err("The request is too long"),
        Err(_) => Err("The request isn't text"),
    }
}

/// Takes one link, on its own or as `{ "url": "…" }`. It ignores any other field.
fn add(core: &Core, text: &str) -> Answer {
    let url = serde_json::from_str::<Value>(text).ok().and_then(|value| value.get("url").and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| text.trim().into());
    match core.add_link(&url) {
        Ok(title) => data(200, &json!({ "title": title })),
        Err(trouble) => data(422, &json!(trouble)),
    }
}

/// The app's page. The browser only loads scripts and styles from this server.
fn page(path: &str, pages: &Pages) -> Answer {
    let path = if path == "/" { "/index.html" } else { path };
    if path.contains("..") {
        return said(404, "Nothing here");
    }
    let Some(found) = pages(path.trim_start_matches('/')) else { return said(404, "Nothing here") };
    let mut answer = bytes(200, kind_of(Path::new(path)), found);
    for (name, value) in [
        ("Content-Security-Policy", "default-src 'self'; img-src 'self' data: https: http:; media-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'"),
        ("Referrer-Policy", "no-referrer"),
        ("X-Content-Type-Options", "nosniff"),
    ] {
        answer.add_header(header(name, value));
    }
    answer
}

/// A file, or the piece of it that a player asks for.
fn file(path: &Path, range: Option<&str>) -> Answer {
    let opened = File::open(path).and_then(|file| Ok((file.metadata()?.len(), file)));
    let Ok((size, mut file)) = opened else { return said(404, "The file isn't where it was saved") };
    let piece = range.and_then(|range| piece(range, size));
    let (from, to) = piece.unwrap_or((0, size.saturating_sub(1)));
    if file.seek(SeekFrom::Start(from)).is_err() {
        return said(404, "The file isn't where it was saved");
    }
    let length = if size == 0 { 0 } else { to - from + 1 };
    let mut headers = vec![header("Content-Type", kind_of(path)), header("Accept-Ranges", "bytes"), header("X-Content-Type-Options", "nosniff")];
    if piece.is_some() {
        headers.push(header("Content-Range", &format!("bytes {from}-{to}/{size}")));
    }
    Response::new(StatusCode(if piece.is_some() { 206 } else { 200 }), headers, Box::new(file.take(length)) as Box<dyn Read + Send>, usize::try_from(length).ok(), None)
        // Without this, tiny_http sends long files in chunks and players can't seek.
        .with_chunked_threshold(usize::MAX)
}

/// Reads "bytes=100-", "bytes=100-200" and "bytes=-500".
fn piece(range: &str, size: u64) -> Option<(u64, u64)> {
    let (from, to) = range.strip_prefix("bytes=")?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (from, to) = match (from.parse::<u64>(), to.parse::<u64>()) {
        (Ok(from), Ok(to)) => (from, to.min(last)),
        (Ok(from), Err(_)) if to.is_empty() => (from, last),
        (Err(_), Ok(end)) if from.is_empty() => (size.saturating_sub(end), last),
        _ => return None,
    };
    (from <= to).then_some((from, to))
}

pub(crate) fn kind_of(path: &Path) -> &'static str {
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ending.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "woff2" => "font/woff2",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "opus" | "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

/// Decodes the "%20" and similar codes in an address.
fn decode(text: &str) -> String {
    let mut out = vec![];
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let code = (*first == b'%').then(|| after.get(..2)).flatten().and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
        out.push(code.unwrap_or(if *first == b'+' { b' ' } else { *first }));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_piece_that_a_player_asks_for() {
        assert_eq!(piece("bytes=100-", 1000), Some((100, 999)));
        assert_eq!(piece("bytes=0-1", 1000), Some((0, 1)));
        assert_eq!(piece("bytes=-500", 1000), Some((500, 999)));
        assert_eq!(piece("bytes=900-5000", 1000), Some((900, 999)));
        assert_eq!(piece("bytes=1000-", 1000), None);
        assert_eq!(piece("bytes=0-", 0), None);
    }

    #[test]
    fn a_browser_knows_what_to_do_with_each_file() {
        // Without a content type, a browser downloads the page and a player rejects the file.
        for (kind, endings) in [
            ("text/html", &["html"][..]),
            ("video/", &["mp4", "m4v", "mov", "webm", "mkv", "MP4"]),
            ("audio/", &["mp3", "m4a", "aac", "opus", "ogg", "flac", "wav"]),
            ("image/", &["jpg", "jpeg", "png", "webp", "gif", "svg"]),
            ("application/octet-stream", &["exe", ""]),
        ] {
            for ending in endings {
                assert!(kind_of(Path::new(&format!("a.{ending}"))).starts_with(kind), "{ending}");
            }
        }
    }

    #[test]
    fn the_key_for_files_is_another_one() {
        let key = new_key();
        assert_eq!(key.len(), 32);
        assert_ne!(files_key(&key), key);
        assert!(same(&key, &key) && !same(&key, &files_key(&key)));
    }

    #[test]
    fn reads_the_marks_of_an_address() {
        assert_eq!(decode("a%20b+c%C3%B1%"), "a b cñ%");
    }
}
