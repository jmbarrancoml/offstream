//! The program for the terminal, run as you would run it, with a home of its own and the fake yt-dlp.

mod desk;

use desk::{Desk, FAKE, names, new_room, open, rooms, seed};
use serde_json::json;
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::time::Duration;
use ytdlp_core::door::{Door, Guest};
use ytdlp_core::store::Store;
use ytdlp_core::types::*;

/// A home with the settings of the app, and what you can ask from it.
struct Home(PathBuf);

impl Home {
    fn new(change: impl FnOnce(&mut Settings)) -> Self {
        let home = Self(new_room());
        let mut settings = programs(home.0.join("Downloads"));
        change(&mut settings);
        seed(&home.app(), &settings);
        home
    }

    fn app(&self) -> PathBuf {
        self.0.join(if cfg!(target_os = "macos") { "Library/Application Support/app.offstream.desktop" } else { ".local/share/app.offstream.desktop" })
    }

    fn command(&self, words: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_offstream-cli"));
        command.args(words).env("HOME", &self.0).env_remove("XDG_DATA_HOME").env(ytdlp_core::system::REHEARSAL, rooms().join("rehearsal"));
        command
    }

    fn run(&self, words: &[&str]) -> (bool, String, String) {
        let Output { status, stdout, stderr } = self.command(words).output().unwrap();
        (status.success(), String::from_utf8(stdout).unwrap(), String::from_utf8(stderr).unwrap())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn programs(folder: PathBuf) -> Settings {
    Settings { folder: folder.to_string_lossy().into(), own_ytdlp: Some(FAKE.into()), own_ffmpeg: Some(FAKE.into()), ..Default::default() }
}

#[test]
fn get_downloads_and_says_where() {
    let home = Home::new(|_| {});
    let to = home.0.join("here");
    let (ok, said, wrong) = home.run(&["get", "https://fake.test/film", "https://fake.test/list", "--to", to.to_str().unwrap()]);
    assert!(ok, "{wrong}");
    assert_eq!(names(&to).iter().filter(|name| name.ends_with(".mp4")).collect::<Vec<_>>(), ["01 - one.mp4", "02 - two.mp4", "03 - three.mp4", "film.mp4"]);
    assert!(said.lines().count() == 8 && said.lines().all(|file| Path::new(file).exists()), "{said}");
    // Its queue isn't the one of the app, and it leaves nothing for the next time.
    assert!(Store::open(&home.app().join("app.db")).unwrap().jobs().unwrap().is_empty());
    let (ok, said, _) = home.run(&["get", "https://fake.test/other", "--height", "480"]);
    assert!(ok && said.lines().count() == 2, "{said}");
    assert_eq!(names(&home.0.join("Downloads")), ["other.en.srt", "other.mp4"]);
}

#[test]
fn get_says_what_failed_and_ends_badly() {
    let home = Home::new(|_| {});
    let (ok, said, wrong) = home.run(&["get", "https://fake.test/film", "https://fake.test/private"]);
    assert!(!ok && said.contains("film.mp4") && wrong.contains("Private video"), "{said}{wrong}");
    let (ok, _, wrong) = home.run(&["get", "not a link"]);
    assert!(!ok && wrong.contains("That isn't a web link"), "{wrong}");
}

/// A server in Docker keeps its things in a folder of its own, and has no browser to take the session from.
#[test]
fn a_server_can_live_in_another_folder_with_a_file_of_cookies() {
    let home = Home::new(|_| {});
    let data = home.0.join("elsewhere");
    let cookies = home.0.join("cookies.txt");
    let there = ["--data", data.to_str().unwrap()];
    for name in ["me", "ana"] {
        seed(&data.join("users").join(name), &programs(home.0.clone()));
    }
    let (ok, said, _) = home.run(&["user", "ana", there[0], there[1]]);
    let (serving, _) = Serving::start(&home, 2, &[there[0], there[1], "--cookies", cookies.to_str().unwrap()]);
    assert!(ok && said.contains(&serving.key("ana")), "{said}");
    drop(serving);
    for name in ["me", "ana"] {
        assert_eq!(Store::open(&data.join("users").join(name).join("app.db")).unwrap().settings().cookies_file.as_deref(), cookies.to_str());
    }
    assert!(!home.app().join("server").exists());
}

#[test]
fn a_wrong_order_explains_itself() {
    let home = Home::new(|_| {});
    let (ok, said, _) = home.run(&["--help"]);
    assert!(ok && ["get", "add", "serve", "user"].iter().all(|order| said.contains(&format!("offstream-cli {order}"))));
    for (words, why) in [
        (&["fly"][..], "Unknown command"),
        (&["get"], "something is missing"),
        (&["get", "https://a.com", "--fast"], "Unknown option: --fast"),
        (&["get", "https://a.com", "--height"], "--height needs a value"),
        (&["get", "https://a.com", "--height", "tall"], "--height needs a number"),
        (&["serve"], "--pages is missing"),
        (&["serve", "--pages", "/nowhere"], "There is no index.html"),
        (&["user", "../me"], "A name can have"),
    ] {
        let (ok, _, wrong) = home.run(words);
        assert!(!ok && wrong.contains(why), "{words:?}: {wrong}");
    }
}

#[test]
fn add_sends_the_link_to_the_open_app() {
    let desk = Desk::new(|_| {});
    let door = Door::open(0, false, vec![Guest { key: "k".into(), core: desk.core.clone() }], Arc::new(|_| None)).unwrap();
    let port = door.port();
    let home = Home::new(|settings| settings.remote = Remote { on: true, network: false, port, key: "k".into() });
    let (ok, said, wrong) = home.run(&["add", "https://fake.test/film"]);
    assert_eq!((ok, said.as_str()), (true, "film\n"), "{wrong}");
    desk.wait(&desk.core.jobs()[0].id, State::Done);
    let (ok, _, wrong) = home.run(&["add", "https://fake.test/list"]);
    assert!(!ok && wrong.contains("This link is a list"), "{wrong}");
    drop(door);
    let (ok, _, wrong) = home.run(&["add", "https://fake.test/film"]);
    assert!(!ok && wrong.contains("The app isn't open"), "{wrong}");
    let closed = Home::new(|_| {});
    assert!(closed.run(&["add", "https://fake.test/film"]).2.contains("Phone and browser"));
}

/// A server that ends with its test.
struct Serving {
    child: Child,
    lines: Vec<String>,
}

impl Serving {
    fn start(home: &Home, users: usize, more: &[&str]) -> (Self, u16) {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let pages = home.0.join("pages");
        fs::create_dir_all(&pages).unwrap();
        fs::write(pages.join("index.html"), "<html>").unwrap();
        fs::write(home.0.join("private.txt"), "mine").unwrap();
        let (port_text, pages) = (port.to_string(), pages.to_string_lossy().into_owned());
        let mut child = home.command(&["serve", "--port", &port_text, "--pages", &pages, "--to", &home.0.join("videos").to_string_lossy()]).args(more).stdout(Stdio::piped()).spawn().unwrap();
        // It writes one line for each user, and opens the door after the last one.
        let lines = BufReader::new(child.stdout.take().unwrap()).lines().take(users).map(Result::unwrap).collect();
        let serving = Self { child, lines };
        desk::until("the door opens", || std::net::TcpStream::connect(("127.0.0.1", port)).ok());
        (serving, port)
    }

    fn key(&self, name: &str) -> String {
        self.lines.iter().find(|line| line.starts_with(&format!("{name}: "))).unwrap().split_once("#key=").unwrap().1.into()
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn a_server_gives_each_user_a_key_and_a_folder_and_closes_well() {
    let home = Home::new(|_| {});
    let users = home.app().join("server/users");
    // They use the fake programs from the start.
    for name in ["me", "ana"] {
        seed(&users.join(name), &programs(home.0.clone()));
    }
    let (ok, said, _) = home.run(&["user", "ana"]);
    let key = said.lines().next().unwrap().strip_prefix("Key for ana: ").unwrap().to_string();
    assert!(ok && key.len() == 32, "{said}");

    let (mut serving, port) = Serving::start(&home, 2, &[]);
    assert_eq!(serving.key("ana"), key, "the key stays the same after a restart");
    assert_ne!(serving.key("me"), key);
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let get = |path: &str| agent.get(format!("http://127.0.0.1:{port}{path}")).call().unwrap().status().as_u16();
    assert_eq!((get("/"), get("/private.txt"), get("/%2e%2e/private.txt")), (200, 404, 404));
    let ask = |name: &str, body: serde_json::Value| {
        let mut answer = agent.post(format!("http://127.0.0.1:{port}{name}")).header("Authorization", format!("Bearer {key}")).send(body.to_string()).unwrap();
        serde_json::from_str::<serde_json::Value>(&answer.body_mut().read_to_string().unwrap()).unwrap()
    };
    assert_eq!(ask("/add", json!({ "url": "https://fake.test/film" }))["title"], "film");
    desk::until("it downloads", || (ask("/api/get_jobs", json!({}))[0]["state"] == "done").then_some(()));
    assert_eq!(names(&home.0.join("videos/ana")), ["film.en.srt", "film.mp4"]);

    unsafe { libc::kill(serving.child.id() as i32, libc::SIGTERM) };
    assert_eq!(serving.child.wait().unwrap().code(), Some(130));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(Store::open(&users.join("ana/app.db")).unwrap().read_note::<u32>("crashes"), Some(0), "it doesn't count as a crash");
    // Whoever opens the same folder finds the download there.
    let again = open_users(&users.join("ana"));
    assert_eq!(again.library().len(), 1);
    again.close();
}

fn open_users(folder: &Path) -> Arc<ytdlp_core::Core> {
    let room = new_room();
    std::os::unix::fs::symlink(folder, room.join("data")).unwrap();
    open(&room, Default::default())
}
