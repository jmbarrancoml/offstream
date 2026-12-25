//! Gets yt-dlp, Deno and ffmpeg, checks that each file is the one its authors published, tries it, and only then uses it.

use crate::args::Tools;
use crate::files;
use crate::types::{Channel, Settings, Trouble, TroubleKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use ureq::ResponseExt;

const ARM: bool = cfg!(target_arch = "aarch64");
const MAC: bool = cfg!(target_os = "macos");

/// The name of the program in the yt-dlp releases. The zip has the same one.
pub const YTDLP: &str = match (MAC, ARM) {
    (true, _) => "yt-dlp_macos",
    (false, true) => "yt-dlp_linux_aarch64",
    (false, false) => "yt-dlp_linux",
};

const DENO: &str = match (MAC, ARM) {
    (true, true) => "deno-aarch64-apple-darwin.zip",
    (true, false) => "deno-x86_64-apple-darwin.zip",
    (false, true) => "deno-aarch64-unknown-linux-gnu.zip",
    (false, false) => "deno-x86_64-unknown-linux-gnu.zip",
};

const FFMPEG: &str = match (MAC, ARM) {
    (true, true) => "macos/arm64",
    (true, false) => "macos/amd64",
    (false, true) => "linux/arm64",
    (false, false) => "linux/amd64",
};

/// What is installed. It lives next to the programs, in `engine.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Installed {
    pub ytdlp: Option<String>,
    pub previous: Option<String>,
    /// The version you went back from. The app doesn't bring it again.
    pub skip: Option<String>,
    pub deno: Option<String>,
    pub ffmpeg: bool,
    /// Seconds since 1970 of the last time it looked for a new version.
    pub checked: f64,
}

/// Where Homebrew, MacPorts and Linux leave programs. An app doesn't see the PATH of your terminal.
const SYSTEM: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin"];

const GITHUB: &str = "https://github.com";
const FFMPEG_SITE: &str = "https://ffmpeg.martin-riedl.de";

pub struct Room {
    folder: PathBuf,
    /// The folders with programs that you already had.
    system: Vec<PathBuf>,
    /// The sites that publish yt-dlp with Deno, and ffmpeg. The tests put their own.
    github: String,
    ffmpeg_site: String,
}

impl Room {
    pub fn new(folder: PathBuf) -> Self {
        // pipx and uv leave gallery-dl in the folder of the person.
        let system = SYSTEM.iter().map(PathBuf::from).chain([files::home().join(".local/bin")]).collect();
        Self { system, ..Self::apart(folder) }
    }

    /// One that brings its own programs even when the computer has them.
    pub fn apart(folder: PathBuf) -> Self {
        Self { folder, system: vec![], github: GITHUB.into(), ffmpeg_site: FFMPEG_SITE.into() }
    }

    fn system(&self, name: &str) -> Option<PathBuf> {
        self.system.iter().map(|folder| folder.join(name)).find(|path| path.exists())
    }

    pub fn installed(&self) -> Installed {
        fs::read(self.folder.join("engine.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    fn save(&self, installed: &Installed) -> io::Result<()> {
        // Written apart and renamed, so a power cut leaves the old one or the new one.
        let part = self.folder.join("engine.json.part");
        fs::write(&part, serde_json::to_vec_pretty(installed)?)?;
        fs::rename(part, self.folder.join("engine.json"))
    }

    fn ytdlp(&self, version: &str) -> PathBuf {
        self.folder.join("yt-dlp").join(version).join(YTDLP)
    }

    /// The programs to use now, or None while yt-dlp or ffmpeg are missing.
    pub fn tools(&self, settings: &Settings) -> Option<Tools> {
        let installed = self.installed();
        let ytdlp = own(&settings.own_ytdlp).or_else(|| installed.ytdlp.as_ref().map(|version| self.ytdlp(version)).filter(|path| path.exists()))?;
        let ours = |name: &str| Some(self.folder.join(name).join(name)).filter(|path| path.exists());
        Some(Tools { ytdlp, deno: ours("deno").or_else(|| self.system("deno")), ffmpeg: Some(own(&settings.own_ffmpeg).or_else(|| self.system("ffmpeg")).or_else(|| ours("ffmpeg"))?), gallery: self.system("gallery-dl") })
    }

    /// Downloads what is missing. `tell` gets how much is done, from 0 to 1.
    pub fn install(&self, settings: &Settings, tell: &dyn Fn(f64)) -> Result<(), Trouble> {
        fs::create_dir_all(&self.folder).map_err(broken)?;
        let mut installed = self.installed();
        let need_ytdlp = own(&settings.own_ytdlp).is_none() &&installed.ytdlp.as_ref().is_none_or(|version| !self.ytdlp(version).exists());
        let need_deno = self.system("deno").is_none() && !self.folder.join("deno/deno").exists();
        let need_ffmpeg = own(&settings.own_ffmpeg).is_none() &&self.system("ffmpeg").is_none() && !self.folder.join("ffmpeg/ffmpeg").exists();
        let steps = [need_ytdlp, need_deno, need_ffmpeg].iter().filter(|need| **need).count().max(1) as f64;
        let mut done = 0.0;

        if need_ytdlp {
            let version = self.latest(settings.channel)?;
            self.bring_ytdlp(settings.channel, &version, &|part| tell(part / steps))?;
            installed.ytdlp = Some(version);
            installed.checked = crate::files::now();
            self.save(&installed).map_err(broken)?;
            done += 1.0;
        }
        if need_deno {
            let base = format!("{}/denoland/deno/releases/latest/download/{DENO}", self.github);
            let sum = fetch_text(&format!("{base}.sha256sum"))?;
            self.bring_zip(&base, first_word(&sum), &self.folder.join("deno"), &|part| tell((done + part) / steps))?;
            installed.deno = version_of(&self.folder.join("deno/deno"));
            self.save(&installed).map_err(broken)?;
            done += 1.0;
        }
        if need_ffmpeg {
            for (at, name) in ["ffprobe", "ffmpeg"].into_iter().enumerate() {
                // That address points at the newest release, and its checksum sits next to the file.
                let url = resolve(&format!("{}/redirect/latest/{FFMPEG}/release/{name}.zip", self.ffmpeg_site))?;
                let sum = fetch_text(&format!("{url}.sha256"))?;
                self.bring_zip(&url, first_word(&sum), &self.folder.join("ffmpeg"), &|part| tell((done + (at as f64 + part) / 2.0) / steps))?;
            }
            installed.ffmpeg = true;
            self.save(&installed).map_err(broken)?;
        }
        tell(1.0);
        Ok(())
    }

    /// Looks for a new yt-dlp and changes to it. Gives true when there was one.
    pub fn update(&self, channel: Channel) -> Result<bool, Trouble> {
        let mut installed = self.installed();
        let version = self.latest(channel)?;
        installed.checked = crate::files::now();
        let same = installed.ytdlp.as_ref() == Some(&version) || installed.skip.as_ref() == Some(&version);
        if !same {
            self.bring_ytdlp(channel, &version, &|_| {})?;
            let old = installed.previous.take();
            installed.previous = installed.ytdlp.replace(version);
            installed.skip = None;
            if let Some(old) = old.filter(|old| Some(old) != installed.ytdlp.as_ref() && Some(old) != installed.previous.as_ref()) {
                let _ = fs::remove_dir_all(self.folder.join("yt-dlp").join(old));
            }
        }
        self.save(&installed).map_err(broken)?;
        Ok(!same)
    }

    /// Goes back to the yt-dlp from before.
    pub fn go_back(&self) -> Result<(), Trouble> {
        let mut installed = self.installed();
        if let Some(previous) = installed.previous.take() {
            installed.skip = installed.ytdlp.clone();
            installed.previous = installed.ytdlp.replace(previous);
            self.save(&installed).map_err(broken)?;
        }
        Ok(())
    }

    /// The name of the newest release. The page redirects to it, and that doesn't count for GitHub's API limit.
    fn latest(&self, channel: Channel) -> Result<String, Trouble> {
        let url = resolve(&format!("{}/{}/releases/latest", self.github, repository(channel)))?;
        let version = url.rsplit('/').next().unwrap_or_default();
        // It becomes part of a path, so it can only be a version.
        if !version.starts_with(|first: char| first.is_ascii_digit()) || !version.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') {
            return Err(Trouble::new(TroubleKind::Engine, format!("Unexpected release address: {url}")));
        }
        Ok(version.into())
    }

    fn bring_ytdlp(&self, channel: Channel, version: &str, tell: &dyn Fn(f64)) -> Result<(), Trouble> {
        let base = format!("{}/{}/releases/download/{version}", self.github, repository(channel));
        let sums = fetch_text(&format!("{base}/SHA2-256SUMS"))?;
        let file = format!("{YTDLP}.zip");
        let sum = sums.lines().find_map(|line| line.strip_suffix(&file).map(str::trim)).ok_or_else(|| Trouble::new(TroubleKind::Engine, format!("{file} isn't in SHA2-256SUMS")))?;
        let folder = self.folder.join("yt-dlp").join(version);
        self.bring_zip(&format!("{base}/{file}"), sum, &folder, tell)?;
        let says = version_of(&self.ytdlp(version));
        if says.as_deref() != Some(version) {
            let _ = fs::remove_dir_all(&folder);
            return Err(Trouble::new(TroubleKind::Engine, format!("yt-dlp {version} answered {says:?}")));
        }
        Ok(())
    }

    /// Downloads a zip, checks it and opens it in `folder`.
    fn bring_zip(&self, url: &str, sum: &str, folder: &Path, tell: &dyn Fn(f64)) -> Result<(), Trouble> {
        let zip = self.folder.join(format!("{}.zip", uuid::Uuid::new_v4()));
        let opened = fetch(url, &zip, sum, tell).and_then(|()| {
            fs::create_dir_all(folder).map_err(broken)?;
            let mut archive = zip::ZipArchive::new(File::open(&zip).map_err(broken)?).map_err(broken)?;
            archive.extract(folder).map_err(broken)
        });
        let _ = fs::remove_file(&zip);
        opened
    }
}

/// The program that you chose, while it is there. If you delete it, the app uses its own.
fn own(path: &Option<String>) -> Option<PathBuf> {
    path.as_ref().map(PathBuf::from).filter(|path| path.exists())
}

fn repository(channel: Channel) -> &'static str {
    match channel {
        Channel::Stable => "yt-dlp/yt-dlp",
        Channel::Nightly => "yt-dlp/yt-dlp-nightly-builds",
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(30))).build().into()
}

fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, Trouble> {
    agent().get(url).call().map_err(|error| {
        let offline = matches!(error, ureq::Error::Io(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Timeout(_));
        Trouble::new(if offline { TroubleKind::Offline } else { TroubleKind::Engine }, format!("{url}: {error}"))
    })
}

/// Where an address ends up after its redirects.
fn resolve(url: &str) -> Result<String, Trouble> {
    Ok(get(url)?.get_uri().to_string())
}

fn fetch_text(url: &str) -> Result<String, Trouble> {
    get(url)?.body_mut().read_to_string().map_err(broken)
}

fn fetch(url: &str, to: &Path, sum: &str, tell: &dyn Fn(f64)) -> Result<(), Trouble> {
    let mut answer = get(url)?;
    let total = answer.body().content_length();
    let mut from = answer.body_mut().as_reader();
    let mut file = File::create(to).map_err(broken)?;
    let mut hash = Sha256::new();
    let mut chunk = vec![0; 128 * 1024];
    let mut done = 0u64;
    loop {
        let read = from.read(&mut chunk).map_err(|error| Trouble::new(TroubleKind::Offline, error))?;
        if read == 0 {
            break;
        }
        hash.update(&chunk[..read]);
        file.write_all(&chunk[..read]).map_err(broken)?;
        done += read as u64;
        if let Some(total) = total.filter(|total| *total > 0) {
            tell(done as f64 / total as f64);
        }
    }
    file.flush().map_err(broken)?;
    let real: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    if real.eq_ignore_ascii_case(sum) { Ok(()) } else { Err(Trouble::new(TroubleKind::Engine, format!("{url} has the checksum {real} and should have {sum}"))) }
}

/// Saves a small picture. Gives None if it can't: a missing cover stops nothing.
pub fn fetch_cover(url: &str, stem: &Path) -> Option<PathBuf> {
    let mut answer = get(url).ok()?;
    let kind = answer.headers().get("content-type")?.to_str().ok()?.to_string();
    let ext = ["jpeg", "png", "webp"].into_iter().find(|ext| kind.contains(ext))?;
    let bytes = answer.body_mut().with_config().limit(10_000_000).read_to_vec().ok()?;
    let path = stem.with_extension(ext);
    fs::write(&path, bytes).ok()?;
    Some(path)
}

fn first_word(text: &str) -> &str {
    text.split_whitespace().next().unwrap_or_default()
}

fn broken(error: impl ToString) -> Trouble {
    let detail = error.to_string();
    let kind = if detail.contains("os error 28") { TroubleKind::Space } else { TroubleKind::Engine };
    Trouble::new(kind, detail)
}

/// Whether an ffmpeg can draw subtitles. The one of Homebrew comes without it.
pub fn burns(ffmpeg: &Path) -> bool {
    let answer = Command::new(ffmpeg).args(["-hide_banner", "-filters"]).output();
    answer.is_ok_and(|answer| String::from_utf8_lossy(&answer.stdout).lines().any(|line| line.split_whitespace().nth(1) == Some("subtitles")))
}

/// What a program says its version is.
pub fn version_of(program: &Path) -> Option<String> {
    let flag = if program.ends_with("ffmpeg") { "-version" } else { "--version" };
    let answer = Command::new(program).arg(flag).output().ok().filter(|answer| answer.status.success())?;
    let text = String::from_utf8_lossy(&answer.stdout);
    // "2026.12.12", "deno 2.9.10 (…)" or "ffmpeg version 9.1 Copyright…"
    text.lines().next()?.split_whitespace().find(|word| word.starts_with(|first: char| first.is_ascii_digit())).map(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tiny_http::{Header, Response, Server};
    use zip::write::SimpleFileOptions;

    /// What the sites that publish the programs would say today.
    struct World {
        newest: &'static str,
        /// What yt-dlp says about itself.
        says: &'static str,
        /// Someone changed the files after their authors published them.
        tampered: bool,
        asked: Vec<String>,
    }

    fn pack(name: &str, says: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(vec![]));
        zip.start_file(name, SimpleFileOptions::default().unix_permissions(0o755)).unwrap();
        write!(zip, "#!/bin/sh\necho '{says}'\n").unwrap();
        zip.finish().unwrap().into_inner()
    }

    fn sum(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The answer to an address: a redirect or a file.
    fn answer(world: &World, path: &str) -> Option<Result<String, Vec<u8>>> {
        let ytdlp = pack(YTDLP, world.says);
        let deno = pack("deno", "deno 2.9.10 (stable)");
        let of = |name: &str| pack(name, &format!("{name} version 9.1 Copyright"));
        let file = path.rsplit('/').next()?;
        Some(match file {
            "latest" if path.contains("/releases/") => Ok(path.replace("latest", &format!("tag/{}", world.newest))),
            _ if path.contains("/releases/tag/") => Err(b"a page".to_vec()),
            "SHA2-256SUMS" => Err(format!("{}  yt-dlp\n{}  {YTDLP}.zip\n", "0".repeat(64), sum(&ytdlp)).into_bytes()),
            _ if path.starts_with("/redirect/latest/") => Ok(format!("/files/{file}")),
            _ if path.starts_with("/files/") => {
                let zip = of(file.split('.').next()?);
                Err(if file.ends_with(".sha256") { format!("{}\n", sum(&zip)).into_bytes() } else { zip })
            }
            _ if file == format!("{DENO}.sha256sum") => Err(format!("{}  {DENO}\n", sum(&deno)).into_bytes()),
            _ if file == DENO => Err(deno),
            _ if file == format!("{YTDLP}.zip") => Err(if world.tampered { pack(YTDLP, "something else") } else { ytdlp }),
            _ => return None,
        })
    }

    /// An empty room that asks a site of its own instead of the real ones.
    fn room() -> (Room, Arc<Mutex<World>>) {
        let server = Server::http("127.0.0.1:0").unwrap();
        let host = format!("http://{}", server.server_addr());
        let world = Arc::new(Mutex::new(World { newest: "2026.12.20", says: "2026.12.20", tampered: false, asked: vec![] }));
        let own = world.clone();
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                let mut world = own.lock().unwrap();
                world.asked.push(request.url().into());
                let _ = match answer(&world, request.url()) {
                    Some(Ok(there)) => request.respond(Response::empty(302).with_header(Header::from_bytes("Location", there).unwrap())),
                    Some(Err(body)) => request.respond(Response::from_data(body)),
                    None => request.respond(Response::empty(404)),
                };
            }
        });
        let folder = std::env::temp_dir().join(format!("ytdlp-engine-{}", uuid::Uuid::new_v4()));
        (Room { github: host.clone(), ffmpeg_site: host, ..Room::apart(folder) }, world)
    }

    fn versions(room: &Room) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(room.folder.join("yt-dlp")).unwrap().map(|one| one.unwrap().file_name().to_string_lossy().into()).collect();
        names.sort();
        names
    }

    #[test]
    fn brings_the_programs_that_are_missing_and_only_once() {
        let (room, world) = room();
        let told = Mutex::new(vec![]);
        let tell = |part| told.lock().unwrap().push(part);
        assert!(room.tools(&Settings::default()).is_none());
        room.install(&Settings::default(), &tell).unwrap();
        let tools = room.tools(&Settings::default()).unwrap();
        assert_eq!((version_of(&tools.ytdlp).as_deref(), version_of(&tools.deno.unwrap()).as_deref(), version_of(&tools.ffmpeg.unwrap()).as_deref()), (Some("2026.12.20"), Some("2.9.10"), Some("9.1")));
        let now = room.installed();
        assert_eq!((now.ytdlp.as_deref(), now.deno.as_deref(), now.ffmpeg), (Some("2026.12.20"), Some("2.9.10"), true));
        assert!(room.folder.join("ffmpeg/ffprobe").exists() && now.checked > 0.0);
        let told = told.into_inner().unwrap();
        assert!(told.is_sorted() && told.last() == Some(&1.0) && told.iter().all(|part| (0.0..=1.0).contains(part)), "{told:?}");
        // Nothing stays from the downloads, and the second time there is nothing to ask.
        assert!(!fs::read_dir(&room.folder).unwrap().any(|one| one.unwrap().path().extension().is_some_and(|ext| ext == "zip" || ext == "part")));
        world.lock().unwrap().asked.clear();
        room.install(&Settings::default(), &|_| {}).unwrap();
        assert!(world.lock().unwrap().asked.is_empty());
        fs::remove_dir_all(&room.folder).unwrap();
    }

    #[test]
    fn your_own_programs_win_and_leave_nothing_to_bring() {
        let (room, world) = room();
        fs::create_dir_all(room.folder.join("deno")).unwrap();
        fs::write(room.folder.join("deno/deno"), "").unwrap();
        let mine = Settings { own_ytdlp: Some("/bin/ls".into()), own_ffmpeg: Some("/bin/cat".into()), ..Default::default() };
        room.install(&mine, &|_| {}).unwrap();
        assert!(world.lock().unwrap().asked.is_empty());
        let tools = room.tools(&mine).unwrap();
        assert_eq!((tools.ytdlp, tools.ffmpeg), ("/bin/ls".into(), Some("/bin/cat".into())));
        // You deleted them, and the app brings its own instead of waiting for them.
        let gone = Settings { own_ytdlp: Some("/nowhere".into()), own_ffmpeg: Some("/nowhere".into()), ..mine };
        assert!(room.tools(&gone).is_none());
        room.install(&gone, &|_| {}).unwrap();
        assert_eq!(version_of(&room.tools(&gone).unwrap().ytdlp).as_deref(), Some("2026.12.20"));
        fs::remove_dir_all(&room.folder).unwrap();
    }

    #[test]
    fn a_file_that_its_authors_did_not_publish_never_runs() {
        let (room, world) = room();
        room.install(&Settings::default(), &|_| {}).unwrap();
        {
            let mut world = world.lock().unwrap();
            (world.newest, world.says, world.tampered) = ("2026.12.24", "2026.12.24", true);
        }
        let trouble = room.update(Channel::Stable).unwrap_err();
        assert!(trouble.kind == TroubleKind::Engine && trouble.detail.contains("checksum"), "{trouble:?}");
        assert_eq!((versions(&room), room.installed().ytdlp.as_deref()), (vec!["2026.12.20".to_string()], Some("2026.12.20")));
        // The checksum is right, but the program answers another version.
        {
            let mut world = world.lock().unwrap();
            (world.says, world.tampered) = ("2020.01.01", false);
        }
        assert!(room.update(Channel::Stable).unwrap_err().detail.contains("answered"));
        assert_eq!(versions(&room), ["2026.12.20"]);
        // An address with anything but a version can't choose a folder.
        for name in ["..", "v1", ""] {
            world.lock().unwrap().newest = name;
            assert_eq!(room.update(Channel::Stable).unwrap_err().kind, TroubleKind::Engine, "{name}");
        }
        assert!(room.tools(&Settings::default()).is_some());
        fs::remove_dir_all(&room.folder).unwrap();
    }

    #[test]
    fn an_update_keeps_one_version_to_go_back_to() {
        let (room, world) = room();
        room.install(&Settings::default(), &|_| {}).unwrap();
        assert!(!room.update(Channel::Stable).unwrap());
        for version in ["2026.12.21", "2026.12.22"] {
            {
                let mut world = world.lock().unwrap();
                (world.newest, world.says) = (version, version);
            }
            assert!(room.update(Channel::Nightly).unwrap());
        }
        assert!(world.lock().unwrap().asked.iter().any(|path| path.starts_with("/yt-dlp/yt-dlp-nightly-builds/")));
        assert_eq!(versions(&room), ["2026.12.21", "2026.12.22"]);
        room.go_back().unwrap();
        let now = room.installed();
        assert_eq!((now.ytdlp.as_deref(), now.previous.as_deref(), now.skip.as_deref()), (Some("2026.12.21"), Some("2026.12.22"), Some("2026.12.22")));
        // It doesn't bring again the one that you left.
        assert!(!room.update(Channel::Nightly).unwrap());
        assert_eq!(version_of(&room.tools(&Settings { own_ffmpeg: Some("/bin/cat".into()), ..Default::default() }).unwrap().ytdlp).as_deref(), Some("2026.12.21"));
        fs::remove_dir_all(&room.folder).unwrap();
    }

    #[test]
    fn says_when_there_is_no_network() {
        let (room, _) = room();
        let room = Room { github: "http://127.0.0.1:1".into(), ..room };
        assert_eq!(room.install(&Settings::default(), &|_| {}).unwrap_err().kind, TroubleKind::Offline);
        fs::remove_dir_all(&room.folder).unwrap();
    }
}
