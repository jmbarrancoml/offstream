//! The app's window, menus and menu bar icon. The downloads are in `ytdlp-core`.

mod commands;
mod finder;
mod menu;
mod tray;
mod words;

use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Theme, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_notification::NotificationExt;
use ytdlp_core::door::{Door, Guest};
use ytdlp_core::types::{Engine, Follow, Item, Job, Remote, Settings};
use ytdlp_core::{Core, Listener, links};

/// Sends the core's changes to the window.
struct Window {
    app: AppHandle,
    /// The text that the menu bar icon shows now.
    tray: Mutex<String>,
}

impl Listener for Window {
    fn jobs(&self, jobs: Vec<Job>) {
        tray::tell(&self.app, &jobs, &self.tray);
        let _ = self.app.emit("jobs", jobs);
    }
    fn library(&self, items: Vec<Item>) {
        let _ = self.app.emit("library", items);
    }
    fn settings(&self, settings: Settings) {
        dress(&self.app, &settings);
        let _ = self.app.emit("settings", settings);
    }
    fn engine(&self, engine: Engine) {
        let _ = self.app.emit("engine", engine);
    }
    fn follows(&self, follows: Vec<Follow>) {
        let _ = self.app.emit("follows", follows);
    }
    fn finished(&self, job: Job) {
        // There's no notification while you're using the window.
        if self.app.get_webview_window("main").is_some_and(|window| window.is_focused().unwrap_or(false)) {
            return;
        }
        let title = job.choice.name.unwrap_or(job.probe.title);
        let _ = self.app.notification().builder().title(title).body(words(&self.app).finished).show();
    }
}

/// The words of the language in use.
#[derive(Default)]
struct Speaking(Mutex<Option<&'static words::Words>>);

fn words(app: &AppHandle) -> &'static words::Words {
    app.state::<Speaking>().0.lock().unwrap_or_else(|broken| broken.into_inner()).unwrap_or_else(|| words::of("en"))
}

/// Quits, but asks first when something is still downloading.
fn quit(app: &AppHandle) {
    if !app.state::<Arc<Core>>().is_busy() {
        return app.exit(0);
    }
    // macOS puts a dialog without a parent window behind the other windows.
    show(app);
    let Some(window) = app.get_webview_window("main") else { return app.exit(0) };
    let (handle, say) = (app.clone(), words(app));
    app.dialog()
        .message(say.quit_text)
        .parent(&window)
        .title(say.quit_title)
        .buttons(MessageDialogButtons::OkCancelCustom(format!("{} {}", say.quit, app.package_info().name), say.stay.into()))
        .show(move |yes| {
            if yes {
                handle.exit(0);
            }
        });
}

/// Applies the settings that aren't in the page: the menus' language, the theme, the menu bar, the Dock, opening at login and the server.
fn dress(app: &AppHandle, settings: &Settings) {
    let say = words::of(&settings.language);
    let before = app.state::<Speaking>().0.lock().unwrap_or_else(|broken| broken.into_inner()).replace(say);
    let anew = before.is_none_or(|before| !std::ptr::eq(before, say));
    if anew && let Err(error) = menu::build(app, say).and_then(|menu| app.set_menu(menu)) {
        eprintln!("Couldn't update the menus: {error}");
    }
    app.set_theme(match settings.theme.as_str() {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    });
    tray::dress(app, settings, say, anew);
    // Without the menu bar icon the app stays in the Dock, or you couldn't open its window again.
    #[cfg(target_os = "macos")]
    let _ = app.set_dock_visibility(settings.dock || !settings.menu_bar);
    let login = app.autolaunch();
    if login.is_enabled().unwrap_or(false) != settings.at_login {
        let _ = if settings.at_login { login.enable() } else { login.disable() };
    }
    tend_door(app, &settings.remote);
}

/// The server for phones and browsers (`door.rs`), with the settings it opened with.
#[derive(Default)]
struct Doorway(Mutex<Option<(Remote, Result<Door, String>)>>);

/// Opens or closes the server, or opens it again if its settings changed.
fn tend_door(app: &AppHandle, remote: &Remote) {
    let doorway = app.state::<Doorway>();
    let mut door = doorway.0.lock().unwrap_or_else(|broken| broken.into_inner());
    if door.as_ref().is_some_and(|(had, _)| had == remote) {
        return;
    }
    // The old one closes first, to free the port.
    *door = None;
    if remote.on {
        let guest = Guest { key: remote.key.clone(), core: app.state::<Arc<Core>>().inner().clone() };
        let handle = app.clone();
        let pages = Arc::new(move |path: &str| handle.asset_resolver().get(path.into()).map(|asset| asset.bytes));
        *door = Some((remote.clone(), Door::open(remote.port, remote.network, vec![guest], pages)));
    }
}

/// Takes the link out of "offstream://add?url=…". It ignores anything else in the address.
fn added(url: &tauri::Url) -> Option<String> {
    let link = url.query_pairs().find(|(name, _)| name == "url")?.1.into_owned();
    links::is_web(&link).then_some(link)
}

/// Shows the window with a link that came from the browser or from another app.
fn add(app: &AppHandle, urls: &[tauri::Url]) {
    for link in urls.iter().filter_map(added) {
        show(app);
        app.state::<Waiting>().0.lock().unwrap_or_else(|broken| broken.into_inner()).push(link);
        let _ = app.emit("added", ());
    }
}

/// Links from other apps that the window hasn't taken yet. One can arrive before the window is ready.
#[derive(Default)]
struct Waiting(Mutex<Vec<String>>);

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Lets Tab reach the buttons. On a Mac it only reaches text fields unless you change a system setting.
#[cfg(target_os = "macos")]
fn tab_reaches_buttons(app: &tauri::App) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window("main") else { return Ok(()) };
    window.with_webview(|webview| {
        // SAFETY: on macOS Tauri gives its live WKWebView here, and runs this on the main thread.
        let view = unsafe { &*webview.inner().cast::<objc2_web_kit::WKWebView>() };
        unsafe { view.configuration().preferences().setTabFocusesLinks(true) };
    })
}

pub fn context() -> tauri::Context {
    tauri::generate_context!()
}

/// Runs the app until you quit. The window test (`tests/window.rs`) passes its own context and gets the app when it's ready.
pub fn run(context: tauri::Context, ready: impl FnOnce(&AppHandle)) {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_deep_link::init())
        .manage(Waiting::default())
        .manage(Doorway::default())
        .manage(Speaking::default())
        .on_menu_event(|app, event| menu::press(app, event.id().as_ref()))
        .setup(|app| {
            let core = Core::open(app.path().app_data_dir()?, Window { app: app.handle().clone(), tray: Mutex::default() })?;
            let settings = core.settings();
            app.manage(core);
            dress(app.handle(), &settings);
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| add(&handle, &event.urls()));
            #[cfg(target_os = "macos")]
            tab_reaches_buttons(app)?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Closing the window hides it, so the downloads go on. You open it again from the Dock.
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                api.prevent_close();
                let _ = window.hide();
            }
            // You may have moved or deleted files while you were in another app.
            WindowEvent::Focused(true) => {
                let core = window.state::<Arc<Core>>().inner().clone();
                std::thread::spawn(move || core.look_again());
            }
            _ => {}
        })
        .invoke_handler(commands::all())
        .build(context)
        .expect("the app couldn't start");
    ready(app.handle());

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show(app),
        RunEvent::Exit => app.state::<Arc<Core>>().close(),
        _ => {}
    });
}
