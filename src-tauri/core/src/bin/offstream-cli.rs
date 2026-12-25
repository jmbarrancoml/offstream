//! The app without its window: downloads from the terminal, and a server for phones and browsers.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use ytdlp_core::door::{self, Door, Guest};
use ytdlp_core::store::Store;
use ytdlp_core::types::*;
use ytdlp_core::{Core, Listener, Nobody, choice, files};

const HELP: &str = "\
offstream-cli get <link>...    downloads the links and waits until they finish
    --sound                    just the audio
    --height <720>             maximum height
    --to <folder>              where to save

offstream-cli add <link>...    sends the links to the app, which must be open and
                               have “Phone and browser” turned on in Settings

offstream-cli serve            serves the page for phones and browsers
    --to <folder>              where to save
    --port <8765>
    --pages <folder>           the dist folder that “pnpm build” creates (required)
    --cookies <file>           a cookies.txt for sites that ask you to sign in
    --data <folder>            where to keep the queue and the settings

offstream-cli user <name>      creates a key for another user, who gets access when
                               you restart “serve”
    --data <folder>            the same one as in “serve”
";

/// What you wrote after the name of the program.
#[derive(Default)]
struct Asked {
    words: Vec<String>,
    sound: bool,
    height: Option<u32>,
    to: Option<PathBuf>,
    port: Option<u16>,
    pages: Option<PathBuf>,
    cookies: Option<PathBuf>,
    data: Option<PathBuf>,
}

impl Asked {
    fn read(words: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut asked = Self::default();
        let mut words = words;
        while let Some(word) = words.next() {
            let mut value = || words.next().ok_or(format!("{word} needs a value"));
            match word.as_str() {
                "--sound" => asked.sound = true,
                "--height" => asked.height = Some(value()?.parse().map_err(|_| "--height needs a number, like 720")?),
                "--port" => asked.port = Some(value()?.parse().map_err(|_| "--port needs a number, like 8765")?),
                "--to" => asked.to = Some(whole(&value()?)?),
                "--pages" => asked.pages = Some(whole(&value()?)?),
                "--cookies" => asked.cookies = Some(whole(&value()?)?),
                "--data" => asked.data = Some(whole(&value()?)?),
                _ if word.starts_with("--") => return Err(format!("Unknown option: {word}")),
                _ => asked.words.push(word),
            }
        }
        Ok(asked)
    }
}

/// The whole path of a file, wherever you call the program from.
fn whole(path: &str) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| error.to_string())
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Where the app keeps its things.
fn app_folder() -> PathBuf {
    let home = files::home();
    let folder = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map_or(home, PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or(home.join(".local/share"), PathBuf::from)
    };
    folder.join("app.offstream.desktop")
}

fn main() -> ExitCode {
    let mut words = std::env::args().skip(1);
    let order = words.next().unwrap_or_default();
    let done = Asked::read(words).and_then(|asked| match order.as_str() {
        "get" if !asked.words.is_empty() => get(asked),
        "add" if !asked.words.is_empty() => add(&asked.words),
        "serve" => serve(asked),
        "user" if asked.words.len() == 1 => user(&asked),
        "" | "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        _ => Err(format!("Unknown command, or something is missing after it.\n\n{HELP}")),
    });
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Closes well when the terminal, or Docker, asks it to end. Otherwise the core would take it for a crash.
fn close_well(cores: Vec<Arc<Core>>) -> Result<(), String> {
    ctrlc::set_handler(move || {
        cores.iter().for_each(|core| core.close());
        std::process::exit(130);
    })
    .map_err(|error| error.to_string())
}

// ---- Downloads from the terminal

/// Writes how the download goes, in one line that changes.
struct Line(Mutex<String>);

impl Listener for Line {
    fn jobs(&self, jobs: Vec<Job>) {
        let Some(job) = jobs.iter().find(|job| job.state == State::Running) else { return };
        let done = job.total.filter(|total| *total > 0).map_or(String::new(), |total| format!("{}%  ", (job.bytes * 100 / total).min(100)));
        let line = format!("{done}{}", job.probe.title);
        let mut last = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
        if *last != line && std::io::stderr().is_terminal() {
            eprint!("\r\x1b[2K{line}");
        }
        *last = line;
    }
}

fn get(asked: Asked) -> Result<(), String> {
    let app = asked.data.clone().unwrap_or_else(app_folder);
    let folder = app.join("terminal");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    // It starts from the settings of the app, with a queue of its own. Two programs can't share one.
    let settings = Store::open(&app.join("app.db")).map(|store| store.settings()).unwrap_or_default();
    let settings = Settings { remote: Remote::default(), notices: vec![], backup: None, hours: None, ..settings };
    Store::open(&folder.join("app.db")).and_then(|store| store.save_settings(&settings)).map_err(|error| error.to_string())?;
    let core = Core::open_with(folder, app.join("engine"), Line(Mutex::default()))?;
    close_well(vec![core.clone()])?;
    core.jobs().iter().for_each(|job| core.remove(&job.id));

    let mut patch = serde_json::Map::new();
    if asked.sound {
        patch.insert("take".into(), "sound".into());
    }
    if let Some(height) = asked.height {
        patch.insert("height".into(), height.into());
    }
    if let Some(to) = &asked.to {
        patch.insert("folder".into(), text(to).into());
    }
    for link in &asked.words {
        let ready = core.read(link, true).map_err(|trouble| format!("{link}\n{}", trouble.detail))?;
        let choice = choice::patched(&ready.choice, &patch)?;
        match ready.list {
            None => core.start(ready.probe, choice, Origin::default()),
            Some(list) => {
                let count = list.entries.len() as u32;
                let picked = (1..).zip(list.entries).map(|(place, entry)| Picked { entry, place, own: Default::default() }).collect();
                core.start_list(&list.title, &ready.probe.site, count, picked, &choice, &Origin::default())?;
            }
        }
    }
    while core.jobs().iter().any(|job| !matches!(job.state, State::Done | State::Failed)) {
        std::thread::sleep(Duration::from_millis(200));
    }
    core.close();

    if std::io::stderr().is_terminal() {
        eprint!("\r\x1b[2K");
    }
    let jobs = core.jobs();
    jobs.iter().filter(|job| job.state == State::Done).flat_map(|job| &job.files).for_each(|file| println!("{file}"));
    let failed: Vec<String> = jobs.iter().filter(|job| job.state == State::Failed).map(|job| format!("{}\n{}", job.probe.title, job.trouble.as_ref().map_or("", |trouble| &trouble.detail))).collect();
    if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
}

fn add(links: &[String]) -> Result<(), String> {
    let remote = Store::open(&app_folder().join("app.db")).map_err(|error| error.to_string())?.settings().remote;
    if !remote.on {
        return Err("First turn on “Phone and browser” in the app's settings".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    for link in links {
        let sent = agent.post(format!("http://127.0.0.1:{}/add", remote.port)).header("Authorization", format!("Bearer {}", remote.key)).send(serde_json::json!({ "url": link }).to_string());
        let mut answer = sent.map_err(|_| "The app isn't open")?;
        let said: serde_json::Value = serde_json::from_str(&answer.body_mut().read_to_string().map_err(|error| error.to_string())?).unwrap_or_default();
        match said["title"].as_str() {
            Some(title) => println!("{title}"),
            None => return Err(said["detail"].as_str().or(said.as_str()).unwrap_or("The app didn't accept the link").into()),
        }
    }
    Ok(())
}

// ---- The server

/// Who the server works for when you haven't named anyone.
const ME: &str = "me";

fn users_folder(asked: &Asked) -> PathBuf {
    asked.data.clone().unwrap_or_else(|| app_folder().join("server")).join("users")
}

/// Makes the place of a user with a key, if they don't have one, and gives their settings.
fn settle(folder: &Path, change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let store = Store::open(&folder.join("app.db")).map_err(|error| error.to_string())?;
    let mut settings = store.settings();
    if settings.remote.key.is_empty() {
        settings.remote.key = door::new_key();
    }
    change(&mut settings);
    store.save_settings(&settings).map_err(|error| error.to_string())?;
    Ok(settings)
}

fn user(asked: &Asked) -> Result<(), String> {
    let name = &asked.words[0];
    // It becomes the name of a folder.
    if name.is_empty() || !name.chars().all(|char| char.is_ascii_alphanumeric() || char == '-' || char == '_') {
        return Err("A name can have letters, numbers, - and _".into());
    }
    let settings = settle(&users_folder(asked).join(name), |_| {})?;
    println!("Key for {name}: {}\nRestart the server to give them access.", settings.remote.key);
    Ok(())
}

fn serve(asked: Asked) -> Result<(), String> {
    let users = users_folder(&asked);
    let to = asked.to.clone().unwrap_or_else(|| PathBuf::from(Settings::default().folder));
    let port = asked.port.unwrap_or(Remote::default().port);
    let pages = asked.pages.clone().ok_or("--pages is missing: give it the dist folder that “pnpm build” creates")?;
    if !pages.join("index.html").exists() {
        return Err(format!("There is no index.html in {}", pages.display()));
    }
    std::fs::create_dir_all(users.join(ME)).map_err(|error| error.to_string())?;
    let mut names: Vec<String> = std::fs::read_dir(&users).map_err(|error| error.to_string())?.flatten().filter(|one| one.path().is_dir()).map(|one| one.file_name().to_string_lossy().into_owned()).collect();
    names.sort();

    let engine = users.with_file_name("engine");
    let mut guests = vec![];
    for name in names {
        let folder = users.join(&name);
        let settings = settle(&folder, |settings| {
            settings.folder = text(&if name == ME { to.clone() } else { to.join(&name) });
            settings.cookies_file = asked.cookies.as_deref().map(text);
            settings.remote = Remote { on: true, network: true, port, key: std::mem::take(&mut settings.remote.key) };
        })?;
        // Nobody looks at a server, so what happens in it only goes to who asks through the door.
        let core = Core::open_with(folder, engine.clone(), Nobody)?;
        println!("{name}: {}", door::address(&settings.remote));
        // They share yt-dlp. The first one brings it, and the rest find it there.
        while matches!(core.engine().state, EngineState::Checking | EngineState::Installing) {
            std::thread::sleep(Duration::from_millis(200));
        }
        guests.push(Guest { key: settings.remote.key, core });
    }
    close_well(guests.iter().map(|guest| guest.core.clone()).collect())?;
    let root = pages.canonicalize().map_err(|error| error.to_string())?;
    let read = move |path: &str| std::fs::read(root.join(path).canonicalize().ok().filter(|file| file.starts_with(&root))?).ok();
    let _door = Door::open(port, true, guests, Arc::new(read))?;
    loop {
        std::thread::park();
    }
}
