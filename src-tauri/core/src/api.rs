//! Everything that a window can ask the core for, by name. The app's own window, the page for the phone and the server use it.

use crate::types::*;
use crate::{Core, choice, door, files, notices, tags};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::path::{Component, Path};
use std::sync::Arc;

/// Who asks. The window is on the computer itself. A guest comes through the door, with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Window,
    Guest,
}

/// The fields of a choice that run programs.
pub const RISKY: [&str; 2] = ["script", "args"];

struct Args(Map<String, Value>);

impl Args {
    /// One argument, as the type that the core needs. One that isn't there counts as null.
    fn take<T: DeserializeOwned>(&mut self, name: &str) -> Result<T, Value> {
        serde_json::from_value(self.0.remove(name).unwrap_or_default()).map_err(|error| json!(format!("{name}: {error}")))
    }

    fn text(&mut self, name: &str) -> Result<String, Value> {
        self.take(name)
    }
}

/// An answer of the core as JSON. The errors are a `Trouble` or a sentence.
fn say<T: Serialize, E: Serialize>(done: Result<T, E>) -> Result<Value, Value> {
    done.map(|value| json!(value)).map_err(|error| json!(error))
}

pub fn call(core: &Arc<Core>, from: From, name: &str, args: Value) -> Result<Value, Value> {
    let mut args = Args(match args {
        Value::Object(args) => args,
        _ => Map::new(),
    });
    let guest = from == From::Guest;
    let choice = |args: &mut Args| -> Result<Choice, Value> {
        let choice = args.take("choice")?;
        Ok(if guest { core.trusted(choice) } else { choice })
    };
    let done = match name {
        "read" => return say(core.read(&args.text("url")?, args.take::<Option<bool>>("all")?.unwrap_or(false))),
        "search" => return say(core.search(&args.text("words")?)),
        "read_text" => json!(core.read_text(&args.text("text")?)),
        "plan" => json!(choice::plan(&args.take("probe")?, &args.take("choice")?)),
        "with_recipe" => return say(core.with_recipe(&args.take("probe")?, args.take::<Option<String>>("id")?.as_deref())),
        "find_tags" => return say(tags::find(&args.text("title")?, &args.text("artist")?)),
        "unlock" => json!(core.unlock(&args.text("url")?, &args.text("password")?)),

        "came_from" => json!(core.came_from(&args.text("url")?, &args.text("page")?, &args.text("title")?)),

        "start" => {
            let choice = choice(&mut args)?;
            json!(core.start(args.take("probe")?, choice, args.take::<Option<Origin>>("origin")?.unwrap_or_default()))
        }
        "start_list" => {
            let choice = choice(&mut args)?;
            let mut picked: Vec<Picked> = args.take("picked")?;
            if guest {
                picked.iter_mut().for_each(|one| safe_patch(&mut one.own));
            }
            let origin = args.take::<Option<Origin>>("origin")?.unwrap_or_default();
            return say(core.start_list(&args.text("title")?, &args.text("site")?, args.take("count")?, picked, &choice, &origin));
        }
        "schedule" => json!(core.schedule(&args.text("id")?, args.take("at")?)),
        "pause" => json!(core.pause(&args.text("id")?)),
        "resume" => json!(core.resume(&args.text("id")?)),
        "retry" => {
            let mut patch: Option<Map<String, Value>> = args.take("patch")?;
            if guest {
                patch.iter_mut().for_each(safe_patch);
            }
            return say(core.retry(&args.text("id")?, patch.map(Value::Object)));
        }
        "remove" => json!(core.remove(&args.text("id")?)),
        "move_job" => json!(core.move_job(&args.text("id")?, &args.text("before")?)),
        "pause_all" => json!(core.pause_all()),
        "resume_all" => json!(core.resume_all()),
        "retry_failed" => json!(core.retry_failed()),
        "clear_done" => json!(core.clear_done()),
        "sleep_at_the_end" => json!(core.sleep_at_the_end(args.take("on")?)),
        "go_private" => json!(core.go_private(args.take("on")?)),
        "get_jobs" => json!(core.jobs()),

        "get_library" => json!(core.library()),
        "trash" => return say(core.trash(&args.text("id")?)),
        "rename" => return say(core.rename(&args.text("id")?, &args.text("name")?)),
        "protect" => json!(core.protect(&args.text("id")?, args.take("on")?)),
        // Only the window can choose any folder of the computer.
        "bring" if !guest => json!(core.bring(Path::new(&args.text("folder")?))),
        "check_originals" => json!(core.check_originals()),
        "transcript" => json!(core.transcript(&args.text("id")?)),

        "get_follows" => json!(core.follows()),
        "follow" => {
            let choice = choice(&mut args)?;
            let follow = Follow::new(args.take("kind")?, &args.text("url")?, &args.text("title")?, choice);
            let id = follow.id.clone();
            core.save_follow(follow);
            json!(id)
        }
        "save_follow" => {
            let follow: Follow = args.take("follow")?;
            let choice = if guest { core.trusted(follow.choice.clone()) } else { follow.choice.clone() };
            json!(core.save_follow(Follow { choice, ..follow }))
        }
        "unfollow" => json!(core.unfollow(&args.text("id")?)),
        "check_follows" => json!(core.check_follows(args.take::<Option<String>>("id")?.as_deref())),
        "follow_text" => {
            let choice = choice::first(&Probe::light("https://www.youtube.com", ""), &core.settings());
            json!(core.follow_file(&args.text("text")?, &choice))
        }

        "feed_address" => {
            let remote = core.settings().remote;
            let id = args.text("id")?;
            json!(remote.on.then(|| door::feed_address(&remote, &id)))
        }

        "get_settings" => json!(core.settings()),
        "save_settings" => {
            let settings: Settings = args.take("settings")?;
            json!(core.save_settings(if guest { core.guest_settings(settings) } else { settings }))
        }
        "save_password" => return say(core.save_password(&args.text("site")?, &args.text("password")?)),
        "settings_text" => json!(core.export_settings()),
        "import_settings" => return say(core.import_settings(&args.text("text")?)),
        "reset_settings" => json!(core.reset_settings()),
        "test_notice" => return say(notices::send(&args.take("notice")?, "Test from Offstream. Your download notifications will arrive here.", None)),
        "log_text" => json!(std::fs::read_to_string(core.log_path()).unwrap_or_default()),

        "get_engine" => json!(core.engine()),
        "update_engine" => return say(core.update_engine()),
        "previous_engine" => return say(core.previous_engine()),
        "space" => json!(files::space(Path::new(&args.text("folder")?))),
        _ => return Err(json!(format!("The app can't do “{name}” here"))),
    };
    Ok(done)
}

/// Leaves out of a change what a guest can't choose.
fn safe_patch(patch: &mut Map<String, Value>) {
    for field in RISKY.iter().chain(&["folder"]) {
        patch.remove(*field);
    }
}

impl Core {
    /// The choice that a recipe gives for a link, or the usual one.
    pub fn with_recipe(&self, probe: &Probe, id: Option<&str>) -> Result<Choice, String> {
        let settings = self.settings();
        let usual = choice::usual(probe, &settings);
        match settings.recipes.iter().find(|recipe| Some(recipe.id.as_str()) == id) {
            Some(recipe) => choice::with_recipe(&usual, recipe),
            None => Ok(usual),
        }
    }

    /// Reads a video and starts it as usual. It is what the browser extension and the Shortcuts of a phone ask for, and they only say which link.
    pub fn add_link(&self, url: &str) -> Result<String, Trouble> {
        let ready = self.read(url, false)?;
        if ready.list.is_some() {
            return Err(Trouble::new(TroubleKind::Unsupported, "This link is a list. Open it in the app to choose its videos."));
        }
        let title = ready.probe.title.clone();
        self.start(ready.probe, ready.choice, Origin::default());
        Ok(title)
    }

    /// A choice from outside. Its programs, its own options and its folder have to be in the settings of this computer.
    fn trusted(&self, mut choice: Choice) -> Choice {
        let settings = self.settings();
        let saved = |field: &str, value: Value| settings.recipes.iter().any(|recipe| recipe.choice.get(field) == Some(&value));
        if choice.script.is_some() && !saved("script", json!(choice.script)) {
            choice.script = None;
        }
        if !choice.args.is_empty() && !saved("args", json!(choice.args)) {
            choice.args.clear();
        }
        if !inside(&choice.folder, &settings.folder) && !saved("folder", json!(choice.folder)) {
            choice.folder = settings.folder;
        }
        choice
    }

    /// Settings from another place, with the programs of this computer. A recipe keeps its script only if it is already here.
    pub(crate) fn safe_settings(&self, mut settings: Settings) -> Settings {
        let mine = self.settings();
        for recipe in &mut settings.recipes {
            let here = mine.recipes.iter().find(|one| one.id == recipe.id);
            for field in RISKY {
                if recipe.choice.get(field) != here.and_then(|one| one.choice.get(field)) {
                    recipe.choice.remove(field);
                }
            }
        }
        Settings { own_ytdlp: mine.own_ytdlp, own_ffmpeg: mine.own_ffmpeg, plugins: mine.plugins, remote: mine.remote, backup: mine.backup, ..settings }
    }

    /// A guest can't choose folders or files of this computer either.
    fn guest_settings(&self, settings: Settings) -> Settings {
        let mine = self.settings();
        let mut settings = self.safe_settings(settings);
        for recipe in &mut settings.recipes {
            let here = mine.recipes.iter().find(|one| one.id == recipe.id).and_then(|one| one.choice.get("folder"));
            let ok = recipe.choice.get("folder").is_none_or(|folder| Some(folder) == here || folder.as_str().is_some_and(|folder| inside(folder, &mine.folder)));
            if !ok {
                recipe.choice.remove("folder");
            }
        }
        Settings { folder: mine.folder, cookies_file: mine.cookies_file, browser: mine.browser, ..settings }
    }
}

fn inside(folder: &str, root: &str) -> bool {
    let folder = Path::new(folder);
    folder.starts_with(root) && !folder.components().any(|part| part == Component::ParentDir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_inside_only_if_it_stays_there() {
        assert!(inside("/home/me/Videos/Music", "/home/me/Videos"));
        assert!(!inside("/home/me/Videos/../.ssh", "/home/me/Videos"));
        assert!(!inside("/home/me/Videos2", "/home/me/Videos"));
        assert!(!inside("/etc", "/home/me/Videos"));
    }

    #[test]
    fn a_patch_from_outside_loses_its_programs() {
        let mut patch = json!({ "script": "/bin/sh", "args": ["--exec", "x"], "folder": "/etc", "height": 720 }).as_object().unwrap().clone();
        safe_patch(&mut patch);
        assert_eq!(Value::Object(patch), json!({ "height": 720 }));
    }
}
