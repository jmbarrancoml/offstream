//! The menu bar of macOS.

use crate::words::Words;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Wry};

pub fn build(app: &AppHandle, say: &Words) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str, keys: &str| MenuItemBuilder::with_id(id, text).accelerator(keys).build(app);
    let name = app.package_info().name.clone();

    let main = SubmenuBuilder::new(app, &name)
        .about_with_text(format!("{} {name}", say.about), None)
        .separator()
        .item(&item("settings", say.settings, "Cmd+,")?)
        .separator()
        .services_with_text(say.services)
        .separator()
        .hide_with_text(format!("{} {name}", say.hide))
        .hide_others_with_text(say.hide_others)
        .show_all_with_text(say.show_all)
        .separator()
        // The one of the system closes without asking.
        .item(&item("quit", &format!("{} {name}", say.quit), "Cmd+Q")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, say.edit)
        .undo_with_text(say.undo)
        .redo_with_text(say.redo)
        .separator()
        .cut_with_text(say.cut)
        .copy_with_text(say.copy)
        .paste_with_text(say.paste)
        .select_all_with_text(say.select_all)
        .build()?;
    let view = SubmenuBuilder::new(app, say.view)
        .item(&item("downloads", say.downloads, "Cmd+1")?)
        .item(&item("library", say.library, "Cmd+2")?)
        .item(&item("following", say.following, "Cmd+3")?)
        .separator()
        .fullscreen_with_text(say.fullscreen)
        .build()?;
    let window = SubmenuBuilder::new(app, say.window).minimize_with_text(say.minimize).maximize_with_text(say.zoom).separator().close_window_with_text(say.close).build()?;

    MenuBuilder::new(app).items(&[&main, &edit, &view, &window]).build()
}

pub fn press(app: &AppHandle, id: &str) {
    match id {
        "quit" => crate::quit(app),
        "settings" | "downloads" | "library" | "following" => {
            crate::show(app);
            let _ = app.emit("go", id);
        }
        _ => {}
    }
}
