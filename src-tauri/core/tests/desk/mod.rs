//! A whole core in a temporary folder, for the tests that need one. What it would do to your computer stays there too.

// Each file of tests uses a part of this.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};
use ytdlp_core::engine::{Installed, YTDLP};
use ytdlp_core::store::Store;
use ytdlp_core::types::*;
use ytdlp_core::{Core, Listener};

/// Stands in for yt-dlp and ffmpeg without going to the network.
pub const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-ytdlp.sh");

#[derive(Clone, Default)]
pub struct Seen {
    pub jobs: Arc<Mutex<Vec<Vec<Job>>>>,
    pub finished: Arc<Mutex<Vec<String>>>,
    pub engine: Arc<Mutex<Vec<EngineState>>>,
}

impl Listener for Seen {
    fn jobs(&self, jobs: Vec<Job>) {
        self.jobs.lock().unwrap().push(jobs);
    }
    fn finished(&self, job: Job) {
        self.finished.lock().unwrap().push(job.id);
    }
    fn engine(&self, engine: Engine) {
        self.engine.lock().unwrap().push(engine.state);
    }
}

pub struct Desk {
    pub room: PathBuf,
    pub core: Arc<Core>,
    pub seen: Seen,
}

/// A folder for all the tests of this program, inside `target`, where `cargo clean` takes what a broken test leaves.
pub fn rooms() -> PathBuf {
    static ONCE: Once = Once::new();
    let rooms = Path::new(env!("CARGO_TARGET_TMPDIR")).join(std::process::id().to_string());
    // SAFETY: it happens before the first core opens, and the rest wait here until it is done.
    ONCE.call_once(|| unsafe { std::env::set_var(ytdlp_core::system::REHEARSAL, rooms.join("rehearsal")) });
    rooms
}

/// An empty folder that no other test has.
pub fn new_room() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let room = rooms().join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
    let _ = fs::remove_dir_all(&room);
    fs::create_dir_all(&room).unwrap();
    room
}

/// What the app wanted to do with the computer, one thing in each line. All the tests write in the same list.
pub fn asked() -> String {
    fs::read_to_string(rooms().join("rehearsal/asked")).unwrap_or_default()
}

pub fn open(room: &Path, seen: Seen) -> Arc<Core> {
    Core::open(room.join("data"), seen).unwrap()
}

/// Leaves the settings in a folder before the core opens it, so it never looks for a yt-dlp to install.
pub fn seed(data: &Path, settings: &Settings) {
    fs::create_dir_all(data).unwrap();
    Store::open(&data.join("app.db")).unwrap().save_settings(settings).unwrap();
}

/// Leaves the fake programs where the app installs the real ones, as if it had brought them today.
pub fn install(data: &Path) {
    let engine = data.join("engine");
    for program in ["yt-dlp/2026.01.02", "yt-dlp/2026.01.01"].map(|folder| format!("{folder}/{YTDLP}")).into_iter().chain(["deno/deno", "ffmpeg/ffmpeg"].map(String::from)) {
        let program = engine.join(program);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(FAKE, program).unwrap();
    }
    let installed = Installed { ytdlp: Some("2026.01.02".into()), previous: Some("2026.01.01".into()), ffmpeg: true, checked: ytdlp_core::files::now(), ..Default::default() };
    fs::write(engine.join("engine.json"), serde_json::to_vec(&installed).unwrap()).unwrap();
}

impl Desk {
    pub fn new(change: impl FnOnce(&mut Settings)) -> Self {
        Self::with(FAKE, FAKE, change)
    }

    pub fn with(ytdlp: &str, ffmpeg: &str, change: impl FnOnce(&mut Settings)) -> Self {
        let room = new_room();
        let mut settings = Settings { folder: room.join("out").to_string_lossy().into(), browser: Browser::None, own_ytdlp: Some(ytdlp.into()), own_ffmpeg: Some(ffmpeg.into()), ..Default::default() };
        change(&mut settings);
        seed(&room.join("data"), &settings);
        let seen = Seen::default();
        Self { core: open(&room, seen.clone()), room, seen }
    }

    pub fn store(&self) -> Store {
        Store::open(&self.room.join("data/app.db")).unwrap()
    }

    pub fn start(&self, name: &str) -> String {
        self.start_with(name, |_| {})
    }

    pub fn start_with(&self, name: &str, change: impl FnOnce(&mut Choice)) -> String {
        self.start_link(&format!("https://fake.test/{name}"), change)
    }

    pub fn start_link(&self, url: &str, change: impl FnOnce(&mut Choice)) -> String {
        let mut ready = self.core.read(url, false).unwrap();
        change(&mut ready.choice);
        self.core.start(ready.probe, ready.choice, Origin::default());
        self.core.jobs().last().unwrap().id.clone()
    }

    pub fn job(&self, id: &str) -> Job {
        self.core.jobs().into_iter().find(|job| job.id == id).unwrap()
    }

    pub fn wait(&self, id: &str, state: State) -> Job {
        let start = Instant::now();
        loop {
            let job = self.job(id);
            if job.state == state {
                return job;
            }
            assert!(start.elapsed() < PATIENCE, "{} is {:?} and not {state:?}: {:?}", job.probe.title, job.state, job.trouble);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The library when it has the file of a download.
    pub fn item(&self, id: &str) -> Item {
        until("it reaches the library", || self.core.library().into_iter().find(|item| item.id == id))
    }

    pub fn log(&self) -> String {
        fs::read_to_string(self.core.log_path()).unwrap()
    }

    pub fn work(&self, id: &str) -> PathBuf {
        self.room.join("data/work").join(id)
    }

    /// The process that the long download leaves running.
    pub fn child(&self, id: &str) -> i32 {
        until("the download starts", || fs::read_to_string(self.work(id).join("child")).ok()?.trim().parse().ok())
    }

    pub fn out(&self) -> Vec<String> {
        names(&self.room.join("out"))
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.core.close();
        let _ = fs::remove_dir_all(&self.room);
    }
}

/// The names of what there is in a folder, in order.
pub fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.file_name().to_string_lossy().into()).collect();
    names.sort();
    names
}

const PATIENCE: Duration = Duration::from_secs(60);

pub fn until<T>(what: &str, look: impl Fn() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(start.elapsed() < PATIENCE, "waited too long for: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// What ffprobe says of a file.
pub fn about(file: &str) -> serde_json::Value {
    let answer = Command::new("ffprobe").args(["-v", "error", "-show_streams", "-show_format", "-show_chapters", "-of", "json", file]).output().unwrap();
    serde_json::from_slice(&answer.stdout).unwrap()
}

/// The codecs of a file with their languages, like "h264 aac:eng", and how many seconds it lasts.
pub fn look(file: &str) -> (String, f64) {
    let about = about(file);
    let streams = about["streams"].as_array().unwrap().iter().map(|stream| {
        let codec = stream["codec_name"].as_str().unwrap_or("?");
        match stream["tags"]["language"].as_str() {
            Some(language) if language != "und" => format!("{codec}:{language}"),
            _ => codec.into(),
        }
    });
    (streams.collect::<Vec<_>>().join(" "), about["format"]["duration"].as_str().unwrap().parse().unwrap())
}

pub fn alive(process: i32) -> bool {
    unsafe { libc::kill(process, 0) == 0 }
}
