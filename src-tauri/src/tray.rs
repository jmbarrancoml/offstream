//! The menu bar icon. It shows the progress, and its menu can add the copied link, pause, resume, open the window and quit.

use crate::words::Words;
use std::sync::Arc;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Wry};
use ytdlp_core::Core;
use ytdlp_core::types::{Job, Settings, State};

const ID: &str = "tray";

/// The text of the menu, like "3 downloads · 42%", and the one beside the icon, like "42%".
fn describe(jobs: &[Job], say: &Words) -> (String, Option<String>) {
    let left = jobs.iter().filter(|job| matches!(job.state, State::Running | State::Waiting)).count();
    let running: Vec<&Job> = jobs.iter().filter(|job| job.state == State::Running).collect();
    let total: u64 = running.iter().filter_map(|job| job.total).sum();
    let bytes: u64 = running.iter().filter(|job| job.total.is_some()).map(|job| job.bytes).sum();
    let part = (total > 0).then(|| (bytes * 100 / total).min(100));
    let text = match left {
        0 => say.nothing.to_string(),
        1 => format!("1 {}", say.one),
        left => format!("{left} {}", say.many),
    };
    match part {
        Some(part) => (format!("{text} · {part}%"), Some(format!("{part}%"))),
        None => (text, None),
    }
}

fn menu(app: &AppHandle, say: &Words, status: &str) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str| MenuItemBuilder::with_id(id, text).build(app);
    MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("status", status).enabled(false).build(app)?)
        .separator()
        .item(&item("paste", say.take_copied)?)
        .item(&item("pause-all", say.pause_all)?)
        .item(&item("resume-all", say.resume_all)?)
        .separator()
        .item(&item("show", say.show)?)
        .item(&item("quit", &format!("{} {}", say.quit, app.package_info().name))?)
        .build()
}

/// Shows or hides the icon, depending on the settings. After a language change it creates the icon again.
pub fn dress(app: &AppHandle, settings: &Settings, say: &Words, anew: bool) {
    if !settings.menu_bar || anew {
        app.remove_tray_by_id(ID);
    }
    if settings.menu_bar && app.tray_by_id(ID).is_none() {
        let icon = tauri::include_image!("icons/tray.png");
        let made = menu(app, say, say.nothing).and_then(|menu| {
            TrayIconBuilder::with_id(ID).icon_templated(icon).menu(&menu).tooltip(&app.package_info().name).on_menu_event(|app, event| press(app, event.id().as_ref())).build(app)
        });
        if let Err(error) = made {
            eprintln!("Couldn't add the menu bar icon: {error}");
        }
    }
}

/// Updates the icon, but only if the text changed, because each update rebuilds the menu.
pub fn tell(app: &AppHandle, jobs: &[Job], last: &std::sync::Mutex<String>) {
    let say = crate::words(app);
    let (status, beside) = describe(jobs, say);
    let mut last = last.lock().unwrap_or_else(|broken| broken.into_inner());
    let Some(tray) = app.tray_by_id(ID).filter(|_| *last != status) else { return };
    let _ = tray.set_title(beside);
    if let Ok(menu) = menu(app, say, &status) {
        let _ = tray.set_menu(Some(menu));
    }
    *last = status;
}

fn press(app: &AppHandle, id: &str) {
    let core = app.state::<Arc<Core>>();
    match id {
        "show" => crate::show(app),
        "pause-all" => core.pause_all(),
        "resume-all" => core.resume_all(),
        "paste" => {
            crate::show(app);
            let _ = app.emit("paste", ());
        }
        // The app's menu already handles "quit".
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ytdlp_core::choice;
    use ytdlp_core::types::Probe;

    #[test]
    fn says_how_much_is_done() {
        let probe = Probe::light("https://a.com", "a");
        let job = |state, bytes| Job { state, bytes, total: Some(200), ..Job::new(probe.clone(), choice::first(&probe, &Settings::default())) };
        let (en, es) = (crate::words::of("en"), crate::words::of("es"));
        assert_eq!(describe(&[], en), ("Nothing downloading".into(), None));
        let jobs = [job(State::Running, 50), job(State::Waiting, 0), job(State::Done, 200)];
        assert_eq!(describe(&jobs, en), ("2 downloads · 25%".into(), Some("25%".into())));
        assert_eq!(describe(&jobs, es).0, "2 descargas · 25%");
    }
}
