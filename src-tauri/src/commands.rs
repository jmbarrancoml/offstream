//! The commands of the window. The ones here open dialogs, files and windows. `ytdlp_core::api` answers the rest by name.

use crate::finder;
use serde_json::Value;
use std::sync::Arc;
use tauri::ipc::Invoke;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use ytdlp_core::api::{self, From};
use ytdlp_core::{Core, door};

type Held<'a> = State<'a, Arc<Core>>;

/// Runs something slow on another thread, so the window doesn't freeze.
async fn away<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tauri::async_runtime::spawn_blocking(work).await.expect("the work doesn't panic")
}

/// A quick call to the core. These are answered in order.
#[tauri::command]
fn ask(core: Held, name: &str, args: Value) -> Result<Value, Value> {
    api::call(core.inner(), From::Window, name, args)
}

/// A call that can take a while, like reading a link.
#[tauri::command]
async fn ask_slow(core: Held<'_>, name: String, args: Value) -> Result<Value, Value> {
    let core = core.inner().clone();
    away(move || api::call(&core, From::Window, &name, args)).await
}

/// The limit for a text file, in bytes. A list of links or a settings backup is much smaller.
const LONGEST_TEXT: u64 = 20_000_000;

/// Asks for a text file and reads it. Returns None if you cancel.
#[tauri::command]
async fn pick_text(app: AppHandle) -> Result<Option<String>, String> {
    away(move || {
        let Some(file) = app.dialog().file().blocking_pick_file() else { return Ok(None) };
        let path = file.into_path().map_err(|error| error.to_string())?;
        if std::fs::metadata(&path).is_ok_and(|about| about.len() > LONGEST_TEXT) {
            return Err("This file is over the 20 MB limit".into());
        }
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    })
    .await
}

/// Asks where to save a text and saves it.
#[tauri::command]
async fn save_text(app: AppHandle, name: String, text: String) -> Result<(), String> {
    away(move || {
        let Some(to) = app.dialog().file().set_file_name(name).blocking_save_file() else { return Ok(()) };
        std::fs::write(to.into_path().map_err(|error| error.to_string())?, text).map_err(|error| error.to_string())
    })
    .await
}

/// The links that came from the browser since the last time.
#[tauri::command]
fn take_added(waiting: State<crate::Waiting>) -> Vec<String> {
    std::mem::take(&mut *waiting.0.lock().unwrap_or_else(|broken| broken.into_inner()))
}

/// The address for phones and the browser extension, with its key. It's None if the server is off, and an error if the port is in use.
#[tauri::command]
fn remote_address(doorway: State<crate::Doorway>) -> Result<Option<String>, String> {
    match &*doorway.0.lock().unwrap_or_else(|broken| broken.into_inner()) {
        Some((remote, Ok(_))) => Ok(Some(door::address(remote))),
        Some((_, Err(error))) => Err(error.clone()),
        None => Ok(None),
    }
}

/// Fails if the app didn't download that file, because the window can't open any other.
fn known(core: &Core, path: &str) -> Result<(), String> {
    if core.knows(path) { Ok(()) } else { Err("The app didn't download that file".into()) }
}

/// Lets the player of the window read one file.
#[tauri::command]
fn play(app: AppHandle, core: Held, path: &str) -> Result<(), String> {
    known(&core, path)?;
    app.asset_protocol_scope().allow_file(path).map_err(|error| error.to_string())
}

#[tauri::command]
fn open_file(app: AppHandle, core: Held, path: &str) -> Result<(), String> {
    known(&core, path)?;
    app.opener().open_path(path, None::<&str>).map_err(|error| error.to_string())
}

#[tauri::command]
fn reveal(app: AppHandle, core: Held, path: &str) -> Result<(), String> {
    known(&core, path)?;
    app.opener().reveal_item_in_dir(path).map_err(|error| error.to_string())
}

/// It's async because on Windows, a window created in a normal command freezes.
#[tauri::command]
async fn open_finder(app: AppHandle, url: String) -> Result<(), String> {
    finder::open(&app, &url)
}

#[tauri::command]
async fn close_finder(app: AppHandle) {
    finder::close(&app);
}

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![ask, ask_slow, pick_text, save_text, take_added, remote_address, play, open_file, reveal, open_finder, close_finder]
}
