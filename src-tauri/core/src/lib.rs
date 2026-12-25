//! The app without its window: it reads links, keeps the queue going and remembers what you downloaded.

pub mod api;
pub mod args;
pub mod choice;
pub mod door;
pub mod engine;
pub mod errors;
mod feed;
pub mod files;
mod finish;
mod follow;
mod gallery;
mod languages;
mod library;
pub mod links;
pub mod lists;
pub mod notices;
pub mod probe;
mod queue;
mod runner;
mod secrets;
pub mod srt;
pub mod store;
pub mod system;
pub mod tags;
pub mod types;
mod voice;

use crate::args::{Tools, Way};
use crate::probe::Found;
use crate::store::{ME, Store};
use crate::types::*;
use crate::voice::Voice;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// Whoever wants to know what changes: the window, or the command line. The phone asks through the door.
pub trait Listener: Send + Sync + 'static {
    fn jobs(&self, _: Vec<Job>) {}
    fn library(&self, _: Vec<Item>) {}
    fn settings(&self, _: Settings) {}
    fn engine(&self, _: Engine) {}
    fn follows(&self, _: Vec<Follow>) {}
    fn finished(&self, _: Job) {}
}

/// Someone who doesn't want to know.
pub struct Nobody;

impl Listener for Nobody {}

/// The videos that the app asks for the first time in each list. You can ask for the rest afterwards.
const FIRST_LOOK: usize = 200;

/// The log starts again when it passes this size.
const LONGEST_LOG: u64 = 2_000_000;
/// A day between one look for a new yt-dlp and the next.
const DAY: f64 = 86_400.0;

struct Now {
    jobs: Vec<Job>,
    /// The downloads that have a program running.
    running: HashMap<String, queue::Running>,
    tries: HashMap<String, u32>,
    settings: Settings,
    engine: Engine,
    /// The window hasn't seen the last progress yet.
    unseen: bool,
    last_start: f64,
    closing: bool,
    /// The passwords of videos, by address. They live as long as the app is open.
    passwords: HashMap<String, String>,
    /// The page and the title of the videos that the app found inside a page, by address.
    pages: HashMap<String, (String, String)>,
    private: bool,
    sleep_at_the_end: bool,
}

impl Now {
    fn new(jobs: Vec<Job>, settings: Settings) -> Self {
        let engine = Engine { state: EngineState::Checking, progress: None, ytdlp: None, deno: None, ffmpeg: None, previous: None, gallery: None, burns: false, trouble: None };
        Self { jobs, running: HashMap::new(), tries: HashMap::new(), settings, engine, unseen: false, last_start: 0.0, closing: false, passwords: HashMap::new(), pages: HashMap::new(), private: false, sleep_at_the_end: false }
    }
}

pub struct Core {
    folder: PathBuf,
    store: Store,
    room: engine::Room,
    now: Mutex<Now>,
    /// Wakes the queue and whoever waits for the engine.
    wake: Condvar,
    reading: Mutex<usize>,
    read_done: Condvar,
    voice: Voice,
}

/// Links read at the same time.
const MOST_READS: usize = 4;

/// Leaves its place to the next link when it goes away.
struct Turn<'a>(&'a Core);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.reading.lock().unwrap_or_else(|broken| broken.into_inner()) -= 1;
        self.0.read_done.notify_one();
    }
}

impl Core {
    /// Opens what the app left in `folder` and starts working.
    pub fn open(folder: PathBuf, listener: impl Listener) -> Result<Arc<Self>, String> {
        let programs = folder.join("engine");
        Self::open_with(folder, programs, listener)
    }

    /// Like `open`, with yt-dlp and the rest in a folder that others share.
    pub fn open_with(folder: PathBuf, programs: PathBuf, listener: impl Listener) -> Result<Arc<Self>, String> {
        fs::create_dir_all(folder.join("covers")).map_err(|error| error.to_string())?;
        let store = Store::open(&folder.join("app.db")).map_err(|error| error.to_string())?;
        // After closing badly twice in a row, the queue waits for you. One of its videos may be the cause.
        let crashes: u32 = store.read_note("crashes").unwrap_or(0);
        let _ = store.note("crashes", &(crashes + 1));
        let mut jobs = store.jobs().unwrap_or_default();
        for job in &mut jobs {
            if job.state == State::Running {
                job.state = State::Waiting;
            }
            if crashes >= 2 && job.state == State::Waiting {
                job.state = State::Paused;
            }
            (job.speed, job.left) = (None, None);
        }
        let now = Now::new(jobs, store.settings());
        let room = engine::Room::new(programs);
        let core = Arc::new(Self { folder, store, room, now: Mutex::new(now), wake: Condvar::new(), reading: Mutex::new(0), read_done: Condvar::new(), voice: Voice::new(listener) });
        core.clone().keep_queue();
        core.clone().keep_follows();
        core.clone().prepare_engine();
        Ok(core)
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    // ---- Links

    /// Reads a link. It waits if yt-dlp is still on its way. With `all`, a list comes to its end however long it is.
    pub fn read(&self, url: &str, all: bool) -> Result<Ready, Trouble> {
        if !links::is_web(url) {
            return Err(Trouble::new(TroubleKind::Unsupported, "That isn't a web link"));
        }
        self.read_any(url, (!all).then_some(FIRST_LOOK))
    }

    /// Looks for videos on YouTube.
    pub fn search(&self, words: &str) -> Result<Ready, Trouble> {
        self.read_any(&format!("ytsearch20:{words}"), None)
    }

    fn read_any(&self, url: &str, most: Option<usize>) -> Result<Ready, Trouble> {
        let (tools, settings) = self.wait_for_tools()?;
        match self.find(url, None, most, &tools, &settings)? {
            Found::List(probe, list) => Ok(self.ready(probe, Some(list))),
            Found::Video(probe) => Ok(Ready { whole: links::list_of(url), ..self.ready(probe, None) }),
            Found::Elsewhere(there) => Err(Trouble::new(TroubleKind::Unsupported, there)),
        }
    }

    /// Gets ready several links that you pasted together, or a list of songs. None when the text has neither.
    pub fn read_text(&self, text: &str) -> Option<Ready> {
        let list = lists::from_text(text)?;
        Some(self.ready(Probe::light("", ""), Some(list)))
    }

    /// Adds to what a link has the choice to start with and what you downloaded before.
    fn ready(&self, mut probe: Probe, mut list: Option<List>) -> Ready {
        if let Some((page, title)) = self.now().pages.get(&probe.url) {
            probe.from = Some(page.clone());
            // The address of a stream ends in something like "master.m3u8", and the page says what it is.
            if !title.is_empty() {
                probe.title = title.clone();
            }
        }
        let had = if list.is_none() {
            let key = probe.key();
            self.library().into_iter().find(|item| item.key == key && !item.missing).map(|item| item.path)
        } else {
            None
        };
        if let Some(list) = &mut list {
            let seen = self.store.seen(ME).unwrap_or_default();
            list.entries.iter_mut().for_each(|entry| entry.had = seen.contains(&entry.key()));
        }
        let now = self.now();
        let mut choice = choice::first(&probe, &now.settings);
        choice.private = now.private;
        choice.number = list.as_ref().is_some_and(|list| list.kind == ListKind::List);
        let plan = choice::plan(&probe, &choice);
        Ready { probe, choice, plan, list, had, whole: None }
    }

    /// Asks yt-dlp what there is in a link, and follows it if it points somewhere else.
    fn find(&self, url: &str, item: Option<u32>, most: Option<usize>, tools: &Tools, settings: &Settings) -> Result<Found, Trouble> {
        let _turn = self.take_turn();
        let mut url = url.to_string();
        for _ in 0..3 {
            let mut found = self.look_at(&url, item, most, tools, settings, false);
            if found.as_ref().is_err_and(|trouble| trouble.kind == TroubleKind::Region) && settings.proxy.is_some() {
                found = self.look_at(&url, item, most, tools, settings, true);
            }
            // Now and then a site answers with nothing and gives no reason, and it answers well the second time.
            if found.as_ref().is_err_and(|trouble| trouble.kind == TroubleKind::Unknown) {
                found = self.look_at(&url, item, most, tools, settings, false);
            }
            if let Err(trouble) = &found {
                // yt-dlp says "generic" of the sites that it doesn't know, and gallery-dl may know them.
                let photos = matches!(trouble.kind, TroubleKind::Photos | TroubleKind::Unsupported | TroubleKind::Unknown) || trouble.detail.contains("[generic]");
                if let Some(probe) = tools.gallery.as_ref().filter(|_| photos).and_then(|gallery| gallery::look_at(gallery, &url, settings, &self.way(&url, false, settings))) {
                    return Ok(Found::Video(probe));
                }
                if !self.now().private {
                    self.log(&format!("read {url}\n{}", trouble.detail));
                }
            }
            match found? {
                Found::Elsewhere(there) if links::is_web(&there) => url = there,
                found => return Ok(found),
            }
        }
        Err(Trouble::new(TroubleKind::Unsupported, "The link redirects too many times"))
    }

    /// What nobody sees in the arguments: the account for a site and the password of a video.
    fn way(&self, url: &str, blocked: bool, settings: &Settings) -> Way {
        let account = settings.accounts.iter().find(|account| links::is_at(url, &account.site));
        let account = account.and_then(|account| Some((account.user.as_str(), secrets::read(&self.folder, &account.site)?)));
        let video = self.now().passwords.get(url).cloned();
        let page = self.now().pages.get(url).map(|(page, _)| page.clone());
        Way { blocked, page, secrets: args::secrets(account.as_ref().map(|(user, password)| (*user, password.as_str())), video.as_deref()) }
    }

    /// Remembers the password of a video until the app closes.
    pub fn unlock(&self, url: &str, password: &str) {
        self.now().passwords.insert(url.into(), password.into());
    }

    /// Remembers the page where a video was, and gives the video its title.
    pub fn came_from(&self, url: &str, page: &str, title: &str) {
        self.now().pages.insert(url.into(), (page.into(), title.trim().into()));
    }

    /// From now on, the app writes nothing down about the links that you paste.
    pub fn go_private(&self, on: bool) {
        self.now().private = on;
    }

    fn look_at(&self, url: &str, item: Option<u32>, most: Option<usize>, tools: &Tools, settings: &Settings, blocked: bool) -> Result<Found, Trouble> {
        let way = self.way(url, blocked, settings);
        let broken = |error: std::io::Error| Trouble::new(TroubleKind::Engine, error);
        let mut child = Command::new(&tools.ytdlp)
            .args(args::to_read(url, item, most, tools, settings, &way))
            .env("LC_ALL", "en_US.UTF-8")
            .stdin(if way.secrets.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(broken)?;
        if let (Some(text), Some(mut input)) = (&way.secrets, child.stdin.take()) {
            let _ = input.write_all(text.as_bytes());
        }
        let output = child.wait_with_output().map_err(broken)?;
        let complaints = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            return Err(errors::read(&complaints));
        }
        let probe = match probe::read(&String::from_utf8_lossy(&output.stdout), url, most)? {
            Found::Video(probe) => Probe { item, ..probe },
            other => return Ok(other),
        };
        if !probe.is_light() {
            return Ok(Found::Video(probe));
        }
        // yt-dlp says why in a warning when the video exists and can't be played.
        let trouble = errors::read(&complaints.replace("WARNING", "ERROR"));
        let kind = if probe.live == Live::Upcoming { TroubleKind::Upcoming } else { trouble.kind };
        let detail = if trouble.detail.is_empty() { "The site returned nothing to download".into() } else { trouble.detail };
        Err(Trouble::new(kind, detail))
    }

    /// Waits until fewer than `MOST_READS` links are being read. Fifty at once would look like an attack to a site.
    fn take_turn(&self) -> Turn<'_> {
        let mut reading = self.reading.lock().unwrap_or_else(|broken| broken.into_inner());
        while *reading >= MOST_READS {
            reading = self.read_done.wait(reading).unwrap_or_else(|broken| broken.into_inner());
        }
        *reading += 1;
        Turn(self)
    }

    // ---- Settings

    pub fn settings(&self) -> Settings {
        self.now().settings.clone()
    }

    pub fn save_settings(self: &Arc<Self>, mut settings: Settings) {
        // An empty key asks for a new one.
        if settings.remote.on && settings.remote.key.is_empty() {
            settings.remote.key = door::new_key();
        }
        let _ = self.store.save_settings(&settings);
        let old = std::mem::replace(&mut self.now().settings, settings.clone());
        self.voice.settings(settings.clone());
        self.wake.notify_all();
        for account in old.accounts.iter().filter(|account| !settings.accounts.iter().any(|one| one.site == account.site)) {
            secrets::forget(&self.folder, &account.site);
        }
        if let Some(folder) = &settings.backup {
            let _ = fs::write(Path::new(folder).join("offstream-settings.json"), self.export_settings());
        }
        if old.channel != settings.channel || old.own_ytdlp != settings.own_ytdlp || old.own_ffmpeg != settings.own_ffmpeg {
            self.clone().prepare_engine();
        }
    }

    /// Saves the password of an account in the Keychain.
    pub fn save_password(&self, site: &str, password: &str) -> Result<(), String> {
        secrets::save(&self.folder, site, password)
    }

    /// The settings as a text to keep or to take to another computer. The keys of other services stay out of it.
    pub fn export_settings(&self) -> String {
        let settings = Settings { notices: vec![], remote: Remote::default(), ..self.settings() };
        serde_json::to_string_pretty(&settings).expect("our own types always become JSON")
    }

    /// Goes back to the first settings. The recipes and the accounts stay.
    pub fn reset_settings(self: &Arc<Self>) {
        let mine = self.settings();
        self.save_settings(Settings { recipes: mine.recipes, accounts: mine.accounts, notices: mine.notices, language: mine.language, ..Settings::default() });
    }

    /// Takes the settings of a file. The parts that can run programs stay out, because the file may come from someone else.
    pub fn import_settings(self: &Arc<Self>, text: &str) -> Result<(), String> {
        let settings: Settings = serde_json::from_str(text).map_err(|_| "This file doesn't have settings from this app".to_string())?;
        // The file doesn't have the keys of other services, so the ones of this computer stay.
        self.save_settings(Settings { notices: self.settings().notices, ..self.safe_settings(settings) });
        Ok(())
    }

    // ---- Engine

    pub fn engine(&self) -> Engine {
        self.now().engine.clone()
    }

    fn set_engine(&self, change: impl FnOnce(&mut Engine)) {
        let engine = {
            let mut now = self.now();
            change(&mut now.engine);
            now.engine.clone()
        };
        self.wake.notify_all();
        self.voice.engine(engine);
    }

    /// Installs what is missing, without making the window wait, and looks for a new yt-dlp once a day.
    fn prepare_engine(self: Arc<Self>) {
        std::thread::spawn(move || {
            let settings = self.settings();
            if self.room.tools(&settings).is_none() {
                self.set_engine(|engine| (engine.state, engine.progress, engine.trouble) = (EngineState::Installing, None, None));
                let last = std::cell::Cell::new(0.0);
                let done = self.room.install(&settings, &|part| {
                    // One message for each 1 %, not for each packet.
                    if part - last.get() >= 0.01 {
                        last.set(part);
                        self.set_engine(|engine| engine.progress = Some(part));
                    }
                });
                if let Err(trouble) = done {
                    self.log(&trouble.detail);
                    return self.set_engine(|engine| (engine.state, engine.trouble) = (EngineState::Failed, Some(trouble)));
                }
            }
            self.describe_engine();
            if settings.own_ytdlp.is_none() && files::now() - self.room.installed().checked > DAY {
                let _ = self.update_engine();
            }
        });
    }

    /// Says which versions are in use.
    fn describe_engine(&self) {
        let Some(tools) = self.room.tools(&self.settings()) else { return };
        let ytdlp = engine::version_of(&tools.ytdlp);
        let deno = tools.deno.as_deref().and_then(engine::version_of);
        let ffmpeg = tools.ffmpeg.as_deref().and_then(engine::version_of);
        let previous = self.room.installed().previous;
        let gallery = tools.gallery.as_deref().and_then(engine::version_of);
        let burns = tools.ffmpeg.as_deref().is_some_and(engine::burns);
        let state = if ytdlp.is_some() { EngineState::Ready } else { EngineState::Failed };
        let trouble = ytdlp.is_none().then(|| Trouble::new(TroubleKind::Engine, format!("{} doesn't answer", tools.ytdlp.display())));
        self.set_engine(|engine| *engine = Engine { state, progress: None, ytdlp, deno, ffmpeg, previous, gallery, burns, trouble });
    }

    /// Looks for a new yt-dlp now. It installs it if there was none.
    pub fn update_engine(&self) -> Result<(), Trouble> {
        let settings = self.settings();
        self.set_engine(|engine| engine.state = EngineState::Checking);
        let done = if self.room.tools(&settings).is_none() {
            self.room.install(&settings, &|part| self.set_engine(|engine| (engine.state, engine.progress) = (EngineState::Installing, Some(part))))
        } else if settings.own_ytdlp.is_some() {
            Ok(())
        } else {
            self.room.update(settings.channel).map(|_| ())
        };
        self.describe_engine();
        if let Err(trouble) = &done {
            self.log(&trouble.detail);
            if self.room.tools(&settings).is_none() {
                self.set_engine(|engine| (engine.state, engine.trouble) = (EngineState::Failed, Some(trouble.clone())));
            }
        }
        done
    }

    pub fn previous_engine(&self) -> Result<(), Trouble> {
        let done = self.room.go_back();
        self.describe_engine();
        done
    }

    fn wait_for_tools(&self) -> Result<(Tools, Settings), Trouble> {
        let mut now = self.now();
        loop {
            if let Some(tools) = self.room.tools(&now.settings) {
                return Ok((tools, now.settings.clone()));
            }
            if now.engine.state == EngineState::Failed {
                return Err(now.engine.trouble.clone().unwrap_or_else(|| Trouble::new(TroubleKind::Engine, "yt-dlp isn't installed")));
            }
            now = self.wake.wait_timeout(now, Duration::from_secs(1)).unwrap_or_else(|broken| broken.into_inner()).0;
        }
    }

    // ---- Log

    pub fn log_path(&self) -> PathBuf {
        self.folder.join("log.txt")
    }

    fn log(&self, text: &str) {
        let path = self.log_path();
        if fs::metadata(&path).is_ok_and(|file| file.len() > LONGEST_LOG) {
            let _ = fs::rename(&path, path.with_extension("old.txt"));
        }
        if let Ok(mut file) = fs::File::options().create(true).append(true).open(path) {
            let _ = writeln!(file, "{} {text}", files::now() as u64);
        }
    }

    /// Stops everything and remembers that it closed well. What was running goes on the next time.
    pub fn close(&self) {
        {
            let mut now = self.now();
            now.closing = true;
            for running in now.running.values_mut() {
                running.stop(queue::Stop::Quit);
            }
            let _ = self.store.save_jobs(&now.jobs);
        }
        self.wake.notify_all();
        let _ = self.store.note("crashes", &0);
    }
}
