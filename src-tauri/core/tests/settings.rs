//! Tests the settings for accounts, the proxy, messages, backups and the programs in use.

mod desk;

use desk::{Desk, new_room, until};
use serde_json::{Value, json};
use std::fs;
use std::sync::{Arc, Mutex};
use ytdlp_core::api::{self, From};
use ytdlp_core::door;
use ytdlp_core::types::*;

#[test]
fn an_account_opens_its_site_and_its_password_goes_away_with_it() {
    let account = |site: &str| Account { site: site.into(), user: "ana".into() };
    let desk = Desk::new(|settings| settings.accounts = vec![account("fake.test"), account("other.test")]);
    let read = || desk.core.read("https://fake.test/club", false).map_err(|trouble| trouble.kind);
    assert_eq!(read().unwrap_err(), TroubleKind::Login);
    desk.core.save_password("fake.test", "it's mine").unwrap();
    assert!(read().is_ok());
    let id = desk.start("club");
    desk.wait(&id, State::Done);
    assert!(!desk.log().contains("mine"), "the log has the password");
    // Removing the account also deletes its password.
    let settings = desk.core.settings();
    let without = |site: &str| {
        desk.core.save_settings(Settings { accounts: settings.accounts.iter().filter(|one| one.site != site).cloned().collect(), ..settings.clone() });
        desk.core.save_settings(settings.clone());
        read()
    };
    assert!(without("other.test").is_ok(), "it forgot the password of another account");
    assert_eq!(without("fake.test").unwrap_err(), TroubleKind::Login);
}

#[test]
fn a_country_block_goes_through_the_proxy() {
    let proxy = |settings: &mut Settings| (settings.proxy, settings.proxy_use) = (Some("http://10.0.0.1:3128".into()), ProxyUse::Blocked);
    let desk = Desk::new(proxy);
    let abroad = desk.start("abroad");
    desk.wait(&abroad, State::Done);
    let here = desk.start("film");
    desk.wait(&here, State::Done);
    let log = desk.log();
    assert!(log.lines().filter(|line| line.ends_with("/film")).all(|line| !line.contains("--proxy")), "{log}");
    let without = Desk::new(|_| {});
    assert_eq!(without.core.read("https://fake.test/abroad", false).unwrap_err().kind, TroubleKind::Region);
}

/// A fake service that keeps the messages it gets.
fn service() -> (String, Arc<Mutex<Vec<Value>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let address = format!("http://{}/hook", server.server_addr());
    let got = Arc::new(Mutex::new(vec![]));
    let keep = got.clone();
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let mut text = String::new();
            request.as_reader().read_to_string(&mut text).unwrap();
            keep.lock().unwrap().push(serde_json::from_str(&text).unwrap_or(Value::String(text)));
            let _ = request.respond(tiny_http::Response::from_string("ok"));
        }
    });
    (address, got)
}

#[test]
fn a_notice_reaches_its_service_and_a_list_says_it_once() {
    let ((all, each), (once, one)) = (service(), service());
    let notice = |to, grouped| Notice { kind: NoticeKind::Webhook, to, chat: String::new(), grouped };
    let desk = Desk::new(|settings| settings.notices = vec![notice(all, false), notice(once, true)]);
    let ready = desk.core.read("https://fake.test/list", false).unwrap();
    let list = ready.list.unwrap();
    let picked = (1..).zip(list.entries).map(|(place, entry)| Picked { entry, place, own: Default::default() }).collect();
    desk.core.start_list(&list.title, &ready.probe.site, 3, picked, &ready.choice, &Origin::default()).unwrap();
    until("the first service gets three", || (each.lock().unwrap().len() == 3).then_some(()));
    until("the other gets one", || (!one.lock().unwrap().is_empty()).then_some(()));
    assert_eq!(one.lock().unwrap().iter().map(|said| said["text"].clone()).collect::<Vec<_>>(), [json!("Finished the list Films")]);

    let failed = desk.start("private");
    desk.wait(&failed, State::Failed);
    until("it says that one failed", || each.lock().unwrap().iter().any(|said| said["text"] == "Couldn't download private").then_some(()));
    let before = each.lock().unwrap().len();
    desk.core.go_private(true);
    let secret = desk.start("secret");
    desk.wait(&secret, State::Done);
    until("it ends", || desk.seen.finished.lock().unwrap().contains(&secret).then_some(()));
    assert_eq!(each.lock().unwrap().len(), before, "a private download told someone");
}

#[test]
fn a_copy_of_the_settings_stays_up_to_date_without_your_keys() {
    let desk = Desk::new(|_| {});
    let notice = Notice { kind: NoticeKind::Telegram, to: "12:secret-token".into(), chat: "7".into(), grouped: false };
    let copies = desk.room.to_string_lossy().into_owned();
    desk.core.save_settings(Settings { parallel: 5, backup: Some(copies), notices: vec![notice.clone()], remote: Remote { on: true, ..Default::default() }, ..desk.core.settings() });
    let key = desk.core.settings().remote.key;
    assert_eq!(key.len(), 32, "turning it on makes a key");
    let copy = fs::read_to_string(desk.room.join("offstream-settings.json")).unwrap();
    assert!(copy.contains("\"parallel\": 5") && !copy.contains("secret-token") && !copy.contains(&key));
    desk.core.save_settings(Settings { parallel: 1, ..desk.core.settings() });
    desk.core.import_settings(&copy).unwrap();
    let now = desk.core.settings();
    assert_eq!((now.parallel, now.notices, now.remote.key), (5, vec![notice], key));
}

#[test]
fn starting_over_keeps_your_recipes_and_your_accounts() {
    let desk = Desk::new(|_| {});
    let recipe = Recipe { id: "a".into(), name: "Music".into(), choice: Default::default(), sites: vec![] };
    let account = Account { site: "a.com".into(), user: "ana".into() };
    // A reset also clears your own programs. Without these fake ones, the app would download the real ones.
    desk::install(&desk.room.join("data"));
    let notice = Notice { kind: NoticeKind::Ntfy, to: "https://ntfy.sh/mine".into(), chat: String::new(), grouped: true };
    let yours = |settings| Settings { recipes: vec![recipe.clone()], accounts: vec![account.clone()], notices: vec![notice.clone()], language: "es".into(), ..settings };
    desk.core.save_settings(yours(Settings { parallel: 9, theme: "dark".into(), ..desk.core.settings() }));
    desk.core.reset_settings();
    assert_eq!(desk.core.settings(), yours(Settings::default()));
}

#[test]
fn a_bad_update_goes_back_to_the_one_before() {
    let desk = Desk::new(|_| {});
    desk::install(&desk.room.join("data"));
    desk.core.save_settings(Settings { own_ytdlp: None, ..desk.core.settings() });
    let id = desk.start("film");
    desk.wait(&id, State::Done);
    let previous = || until("it knows them", || desk.core.engine().previous);
    assert_eq!(previous(), "2026.01.01");
    desk.core.previous_engine().unwrap();
    assert_eq!(previous(), "2026.01.02");
    let id = desk.start("other");
    desk.wait(&id, State::Done);
}

#[test]
fn says_which_programs_it_uses() {
    let desk = Desk::new(|_| {});
    let engine = until("they answer", || Some(desk.core.engine()).filter(|engine| engine.state == EngineState::Ready));
    assert_eq!((engine.ytdlp.as_deref(), engine.ffmpeg.as_deref(), engine.burns), (Some("2026.01.02"), Some("2026.01.02"), false));
    // With a yt-dlp of your own there is nothing to update.
    desk.core.update_engine().unwrap();
    assert_eq!(desk.core.engine().state, EngineState::Ready);

    let program = |name: &str, does: &str| {
        let path = new_room().join(name);
        fs::write(&path, format!("#!/bin/sh\n{does}\n")).unwrap();
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        Some(path.to_string_lossy().into_owned())
    };
    desk.core.save_settings(Settings { own_ffmpeg: program("ffmpeg", "echo 9.1"), ..desk.core.settings() });
    until("it looks at the new one", || desk.core.engine().ffmpeg.filter(|version| version == "9.1"));
    desk.core.save_settings(Settings { own_ytdlp: program("yt-dlp", "exit 1"), ..desk.core.settings() });
    let engine = until("it says that it doesn't work", || Some(desk.core.engine()).filter(|engine| engine.state == EngineState::Failed));
    assert_eq!(engine.trouble.unwrap().kind, TroubleKind::Engine);
}

/// Calls the core by name, like the window and the page.
fn ask(desk: &Desk, from: From, name: &str, args: Value) -> Result<Value, Value> {
    api::call(&desk.core, from, name, args)
}

#[test]
fn each_question_answers_by_its_name() {
    let desk = Desk::new(|_| {});
    let say = |name: &str, args: Value| ask(&desk, From::Window, name, args).unwrap_or_else(|error| panic!("{name}: {error}"));
    let ready = say("read", json!({ "url": "https://fake.test/film" }));
    let (probe, choice) = (&ready["probe"], &ready["choice"]);
    assert_eq!(say("plan", json!({ "probe": probe, "choice": choice })), ready["plan"]);
    assert_eq!(&say("with_recipe", json!({ "probe": probe, "id": null })), choice);
    assert_eq!(say("read_text", json!({ "text": "https://a.com/1\nhttps://a.com/2" }))["list"]["entries"].as_array().unwrap().len(), 2);
    assert_eq!(say("search", json!({ "words": "bunny" }))["probe"]["title"], "ytsearch20:bunny");

    say("start", json!({ "probe": probe, "choice": choice, "origin": { "paused": true } }));
    let id = say("get_jobs", json!({}))[0]["id"].clone();
    let state = || say("get_jobs", json!({}))[0]["state"].clone();
    assert_eq!(state(), "paused");
    say("schedule", json!({ "id": id, "at": 4e9 }));
    assert_eq!(state(), "waiting");
    say("pause", json!({ "id": id }));
    say("move_job", json!({ "id": id, "before": "last" }));
    assert_eq!(state(), "paused");
    say("resume", json!({ "id": id }));
    desk.wait(id.as_str().unwrap(), State::Done);
    desk.item(id.as_str().unwrap());

    say("rename", json!({ "id": id, "name": "Mine" }));
    say("protect", json!({ "id": id, "on": true }));
    let item = say("get_library", json!({}))[0].clone();
    assert_eq!((&item["title"], &item["protected"]), (&json!("Mine"), &json!(true)));
    assert_eq!(say("transcript", json!({ "id": id })), json!([]));
    say("trash", json!({ "id": id }));
    assert_eq!((say("get_library", json!({})), say("get_jobs", json!({}))), (json!([]), json!([])));

    let follow = say("follow", json!({ "kind": "channel", "url": "https://fake.test/list", "title": "Films", "choice": choice }));
    assert_eq!(say("get_follows", json!({}))[0]["id"], follow);
    assert_eq!(say("feed_address", json!({ "id": follow })), Value::Null, "nobody can reach it while the door is closed");
    desk.core.save_settings(Settings { remote: Remote { on: true, port: 1234, key: "k".into(), ..Default::default() }, ..desk.core.settings() });
    let feed = say("feed_address", json!({ "id": follow }));
    assert!(feed.as_str().unwrap().ends_with(&format!(":1234/feed/{}.xml?key={}", follow.as_str().unwrap(), door::files_key("k"))), "{feed}");
    say("unfollow", json!({ "id": follow }));
    assert_eq!(say("get_follows", json!({})), json!([]));

    assert!(say("log_text", json!({})).as_str().unwrap().contains("https://fake.test/film"));
    assert!(say("space", json!({ "folder": desk.room.join("not/yet") })).as_u64().unwrap() > 0);
    assert_eq!(say("get_engine", json!({}))["ytdlp"], "2026.01.02");
}

/// Tries each call that takes a choice. A phone can't use one to run programs or write to another folder.
#[test]
fn a_guest_finds_no_other_way_in() {
    let desk = Desk::new(|settings| settings.parallel = 1);
    let say = |name: &str, args: Value| ask(&desk, From::Guest, name, args).unwrap_or_else(|error| panic!("{name}: {error}"));
    let mine = desk.core.settings();
    let list = say("read", json!({ "url": "https://fake.test/list" }));
    let evil = json!({ "script": "/tmp/evil", "args": ["--exec", "evil"], "folder": "/etc" });
    let mut choice = list["choice"].clone();
    choice.as_object_mut().unwrap().extend(evil.as_object().unwrap().clone());
    let safe = |choice: &Choice| (choice.script.clone(), choice.args.len(), choice.folder.clone()) == (None, 0, mine.folder.clone());

    let picked = json!([{ "entry": list["list"]["entries"][0], "place": 1, "own": evil }, { "entry": list["list"]["entries"][1], "place": 2 }]);
    say("start_list", json!({ "title": "A", "site": "fake.test", "count": 2, "picked": picked, "choice": choice, "origin": { "paused": true } }));
    let jobs = desk.core.jobs();
    assert!(jobs.len() == 2 && jobs.iter().all(|job| safe(&job.choice)), "{jobs:?}");
    say("retry", json!({ "id": jobs[0].id, "patch": evil }));
    assert!(desk.core.jobs().iter().all(|job| safe(&job.choice)));

    say("follow", json!({ "kind": "channel", "url": "https://fake.test/none", "title": "Films", "choice": choice }));
    let mut follow = say("get_follows", json!({}))[0].clone();
    assert!(safe(&desk.core.follows()[0].choice));
    follow["choice"] = choice;
    say("save_follow", json!({ "follow": follow }));
    assert!(safe(&desk.core.follows()[0].choice));

    let recipe = |id: &str, choice: Value| json!({ "id": id, "name": id, "choice": choice });
    let mut settings = json!(mine);
    settings["recipes"] = json!([recipe("a", evil), recipe("b", json!({ "folder": format!("{}/Music", mine.folder) }))]);
    say("save_settings", json!({ "settings": settings }));
    let recipes = desk.core.settings().recipes;
    assert_eq!((json!(recipes[0].choice), &recipes[1].choice["folder"]), (json!({}), &json!(format!("{}/Music", mine.folder))));
}

/// A phone can use the programs and folders saved in a recipe, but can't change them.
#[test]
fn a_guest_can_use_your_recipes() {
    let desk = Desk::new(|settings| {
        let choice = json!({ "script": "/usr/bin/true", "args": ["--no-mtime"], "folder": "/tmp/films" }).as_object().unwrap().clone();
        settings.recipes = vec![Recipe { id: "a".into(), name: "A".into(), choice, sites: vec![] }];
    });
    let say = |name: &str, args: Value| ask(&desk, From::Guest, name, args).unwrap();
    let probe = say("read", json!({ "url": "https://fake.test/film" }))["probe"].clone();
    let started = |change: Value| {
        let mut choice = say("with_recipe", json!({ "probe": probe, "id": "a" }));
        choice.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        say("start", json!({ "probe": probe, "choice": choice, "origin": { "paused": true } }));
        let choice = desk.core.jobs().pop().unwrap().choice;
        (choice.script.unwrap_or_default(), choice.args.join(" "), choice.folder)
    };
    let (script, args, folder) = ("/usr/bin/true".to_string(), "--no-mtime".to_string(), "/tmp/films".to_string());
    assert_eq!(started(json!({})), (script.clone(), args.clone(), folder.clone()));
    assert_eq!(started(json!({ "script": "/tmp/evil" })), (String::new(), args.clone(), folder.clone()));
    assert_eq!(started(json!({ "args": ["--no-mtime", "--exec", "evil"] })), (script.clone(), String::new(), folder));
    assert_eq!(started(json!({ "folder": "/tmp/films/../../etc" })), (script, args, desk.core.settings().folder));
}

#[test]
fn a_question_that_makes_no_sense_says_what_is_wrong() {
    let desk = Desk::new(|_| {});
    let fails = |from, name: &str, args: Value| ask(&desk, from, name, args).unwrap_err().to_string();
    assert!(fails(From::Window, "pause", json!({})).contains("id: "));
    assert!(fails(From::Window, "schedule", json!({ "id": "a", "at": "soon" })).contains("at: "));
    assert!(fails(From::Window, "explode", json!({})).contains("explode"));
    assert!(fails(From::Guest, "bring", json!({ "folder": "/" })).contains("bring"));
    assert!(fails(From::Window, "read", json!({ "url": "https://fake.test/empty-bot" })).contains(r#""kind":"bot""#));
    // A call for a download or channel that no longer exists does nothing.
    for name in ["pause", "resume", "remove", "retry", "trash", "unfollow"] {
        assert!(ask(&desk, From::Window, name, json!({ "id": "nobody" })).is_ok(), "{name}");
    }
}
