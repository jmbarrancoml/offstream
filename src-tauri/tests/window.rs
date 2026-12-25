//! The app itself: its real window, over the real core, with a fake yt-dlp. The window stays hidden while the test uses it.
//!
//! It has its own `main` because macOS only lets the first thread of a program have windows. It needs the built page and
//! the app that you install, not the one of `pnpm tauri dev`: `cargo test --test window --features tauri/custom-protocol`.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{env, fs, thread};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use ytdlp_core::store::Store;
use ytdlp_core::system::REHEARSAL;
use ytdlp_core::types::{Browser, Item, Kind, Remote, Settings};

const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/core/tests/fake-ytdlp.sh");
const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/icons/32x32.png");

fn main() {
    // `cargo test some_name` runs this program too.
    if env::args().skip(1).any(|asked| !asked.starts_with('-')) {
        return;
    }
    assert!(!tauri::is_dev(), "add --features tauri/custom-protocol, or the window looks for the page of `pnpm dev`");
    let Some(home) = env::var_os(REHEARSAL).map(|folder| PathBuf::from(folder).parent().unwrap().to_path_buf()) else {
        // The app runs in another program, with a home of its own. There it finds its folder, Downloads and the data of its pages.
        let home = env::temp_dir().join(format!("ytdlp-window-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let end = Command::new(env::current_exe().unwrap()).env("HOME", &home).env("CFFIXED_USER_HOME", &home).env(REHEARSAL, home.join("rehearsal")).status();
        let _ = fs::remove_dir_all(&home);
        std::process::exit(end.unwrap().code().unwrap_or(1));
    };

    let mut context = offstream_lib::context();
    let window = &mut context.config_mut().app.windows[0];
    (window.visible, window.focus) = (false, false);
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    seed(&home, &home.join("Library/Application Support").join(&context.config().identifier), port);

    offstream_lib::run(context, move |app| {
        let app = app.clone();
        thread::spawn(move || {
            let result = thread::spawn({
                let (app, home) = (app.clone(), home.clone());
                move || check(&app, &home, port)
            })
            .join();
            println!("the window: {}", if result.is_ok() { "ok" } else { "FAILED" });
            app.exit(i32::from(result.is_err()));
        });
    });
}

/// Leaves the settings, and a download with its cover, where the app looks for them.
fn seed(home: &Path, data: &Path, port: u16) {
    let cover = data.join("covers/old");
    let film = home.join("Downloads/old.png");
    for file in [&cover, &film] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::copy(PICTURE, file).unwrap();
    }
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let store = Store::open(&data.join("app.db")).unwrap();
    let settings = Settings {
        browser: Browser::None,
        own_ytdlp: Some(FAKE.into()),
        own_ffmpeg: Some(FAKE.into()),
        language: "en".into(),
        text: "large".into(),
        // It doesn't look at what you have copied, tell you anything or appear in the Dock.
        offer_clipboard: false,
        notify: false,
        dock: false,
        awake: false,
        remote: Remote { on: true, network: false, port, key: "the-key".into() },
        ..Default::default()
    };
    store.save_settings(&settings).unwrap();
    let item = Item {
        id: "old".into(),
        url: "https://fake.test/old".into(),
        site: "fake.test".into(),
        title: "An old one".into(),
        author: None,
        duration: Some(10.0),
        thumbnail: Some(text(&cover)),
        kind: Kind::Video,
        quality: "720p".into(),
        path: text(&film),
        files: vec![text(&film)],
        bytes: 1000,
        finished: 1,
        missing: false,
        key: "old".into(),
        follow: None,
        published: None,
        protected: false,
        gone: false,
    };
    store.save_item(&item).unwrap();
}

/// Runs some code in the page and gives what it returns.
fn look(window: &WebviewWindow, code: &str) -> Value {
    let (tell, told) = mpsc::channel();
    let code = format!("(() => {{ try {{ return {code} }} catch (error) {{ return `${{error}}` }} }})()");
    window.eval_with_callback(code, move |value| drop(tell.send(value))).unwrap();
    // While the page loads nobody answers.
    told.recv_timeout(Duration::from_secs(10)).ok().and_then(|answer| serde_json::from_str(&answer).ok()).unwrap_or(Value::Null)
}

/// Waits until some code of the page gives true.
fn until(window: &WebviewWindow, what: &str, code: &str) {
    let start = Instant::now();
    let mut last = Value::Null;
    while start.elapsed() < Duration::from_secs(20) {
        last = look(window, code);
        if last == json!(true) {
            return println!("  {what}: ok");
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("{what}: it says {last}, and the page says {}", look(window, "document.body.innerText"));
}

/// Asks the door for something, as a phone does.
fn visit(port: u16, request: &str) -> String {
    let mut line = TcpStream::connect(("127.0.0.1", port)).expect("the door is open");
    line.write_all(format!("{request}\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
    let mut answer = vec![];
    line.read_to_end(&mut answer).unwrap();
    String::from_utf8_lossy(&answer).into_owned()
}

fn check(app: &AppHandle, home: &PathBuf, port: u16) {
    let start = Instant::now();
    let window = loop {
        // It comes with the first turn of the app.
        match app.get_webview_window("main") {
            Some(window) => break window,
            None => assert!(start.elapsed() < Duration::from_secs(20), "the app has no window"),
        }
        thread::sleep(Duration::from_millis(20));
    };
    let button = |name: &str| format!("[...document.querySelectorAll('button')].find((one) => (one.ariaLabel ?? one.textContent).trim() === '{name}')");
    let press = |name: &str| {
        until(&window, &format!("the button “{name}”"), &format!("{}?.disabled === false", button(name)));
        look(&window, &format!("{}.click()", button(name)));
    };
    let says = |what: &str, text: &str| until(&window, what, &format!("document.querySelector('main').innerText.includes({})", json!(text)));

    until(&window, "the page opens", "document.querySelectorAll('nav button').length > 2");
    // On a computer in another language the page starts again to change it.
    until(&window, "the settings arrive", "document.documentElement.lang === 'en' && document.documentElement.dataset.text === 'large'");

    // From the link to the file.
    look(
        &window,
        "(() => { const data = new DataTransfer(); data.setData('text', 'https://fake.test/film');
            document.body.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true })) })()",
    );
    press("Download");
    says("it finishes", "Finished");
    assert_eq!(fs::read_to_string(home.join("Downloads/film.mp4")).expect("the file is in Downloads"), "video");

    // What the menu of the app sends.
    app.emit("go", "library").unwrap();
    says("the menu changes the screen", "An old one");
    says("the new one is in the library", "film");

    // The files that the window can show: its covers, and a download only when you play it.
    let show = |what: &str, path: &Path, good: bool| {
        look(
            &window,
            &format!(
                "(() => {{ window.seen = null; const one = new Image(); one.onload = () => (window.seen = true); one.onerror = () => (window.seen = false);
                    one.src = window.__TAURI_INTERNALS__.convertFileSrc({}) }})()",
                json!(path)
            ),
        );
        until(&window, what, &format!("window.seen === {good}"));
    };
    let film = home.join("Downloads/old.png");
    show("a cover is seen", &app.path().app_data_dir().unwrap().join("covers/old"), true);
    show("a file is closed", &film, false);
    let play = |path: &Path| {
        look(&window, &format!("(window.played = null, window.__TAURI_INTERNALS__.invoke('play', {{ path: {} }}).then(() => (window.played = 'yes'), () => (window.played = 'no')), 1)", json!(path)));
    };
    play(&film);
    until(&window, "a download can be played", "window.played === 'yes'");
    show("and then its file opens", &film, true);
    play(Path::new("/etc/passwd"));
    until(&window, "nothing else can", "window.played === 'no'");

    // The page for the phone goes inside the app.
    let page = visit(port, "GET / HTTP/1.1");
    assert!(page.starts_with("HTTP/1.1 200") && page.contains("<div id=\"root\">"), "the phone gets the page: {page}");
    let script = page.split("src=\"").nth(1).and_then(|rest| rest.split('"').next()).expect("the page has a script");
    assert!(visit(port, &format!("GET {script} HTTP/1.1")).starts_with("HTTP/1.1 200"), "and its script");
    assert!(visit(port, "GET /api/changes HTTP/1.1").starts_with("HTTP/1.1 401"), "without the key it says nothing");
    assert!(visit(port, "GET /api/changes HTTP/1.1\r\nAuthorization: Bearer the-key").contains("An old one"), "and with it, what there is");

    // A change of the settings reaches the window, and stays for the next time.
    look(
        &window,
        "(() => { const ask = (name, args) => window.__TAURI_INTERNALS__.invoke('ask', { name, args });
            ask('get_settings', {}).then((settings) => ask('save_settings', { settings: { ...settings, language: 'es' } })) })()",
    );
    until(&window, "it speaks Spanish", "document.documentElement.lang === 'es' && document.querySelector('nav').innerText.includes('Descargas')");
}
