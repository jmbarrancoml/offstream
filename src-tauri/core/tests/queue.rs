//! Tests the core with a fake yt-dlp, `fake-ytdlp.sh`, so it doesn't use the network.

mod desk;

use desk::{Desk, alive, asked, open, until};
use std::fs;
use std::sync::Arc;
use std::time::Duration;
use ytdlp_core::door::{self, Door, Guest};
use ytdlp_core::files;
use ytdlp_core::types::*;

#[test]
fn a_download_ends_in_its_folder_and_in_the_library() {
    let desk = Desk::new(|_| {});
    let id = desk.start("film");
    let done = desk.wait(&id, State::Done);
    assert_eq!(desk.out(), ["film.en.srt", "film.mp4"]);
    assert_eq!(done.files.len(), 2);
    assert!(done.files[0].ends_with("film.mp4"));
    let item = &desk.core.library()[0];
    assert_eq!((item.title.as_str(), item.quality.as_str(), item.missing), ("film", "720p", false));
    assert!(!desk.work(&id).exists());
    let progress: Vec<u64> = desk.seen.jobs.lock().unwrap().iter().flatten().map(|job| job.bytes).collect();
    assert!(progress.contains(&400), "{progress:?}");
}

#[test]
fn tells_you_when_one_finishes() {
    let desk = Desk::new(|_| {});
    let id = desk.start("film");
    until("it says so", || desk.seen.finished.lock().unwrap().contains(&id).then_some(()));
    let quiet = Desk::new(|settings| settings.notify = false);
    let id = quiet.start("film");
    quiet.wait(&id, State::Done);
    until("it is in the library", || (!quiet.core.library().is_empty()).then_some(()));
    assert!(quiet.seen.finished.lock().unwrap().is_empty());
}

#[test]
fn a_second_copy_gets_a_number_and_a_rename_moves_the_subtitles_too() {
    let desk = Desk::new(|_| {});
    let first = desk.start("film");
    desk.wait(&first, State::Done);
    let second = desk.start("film");
    desk.wait(&second, State::Done);
    assert_eq!(desk.out(), ["film 2.en.srt", "film 2.mp4", "film.en.srt", "film.mp4"]);
    desk.core.rename(&first, "Other: name").unwrap();
    assert_eq!(desk.out(), ["Other - name.en.srt", "Other - name.mp4", "film 2.en.srt", "film 2.mp4"]);
    assert!(desk.core.library().iter().all(|item| !item.missing));
    let job = desk.job(&first);
    assert_eq!((job.choice.name.as_deref(), &job.files), (Some("Other - name"), &desk.core.library().iter().find(|item| item.id == first).unwrap().files));
}

#[test]
fn a_delete_takes_the_subtitles_too_and_leaves_the_rest() {
    let desk = Desk::new(|_| {});
    let first = desk.start("film");
    desk.wait(&first, State::Done);
    let second = desk.start("other");
    desk.wait(&second, State::Done);
    desk.core.trash(&first).unwrap();
    assert_eq!(desk.out(), ["other.en.srt", "other.mp4"]);
    assert_eq!(desk.core.library().iter().map(|item| item.title.as_str()).collect::<Vec<_>>(), ["other"]);
    assert_eq!(desk.core.jobs().iter().map(|job| &job.id).collect::<Vec<_>>(), [&second]);
}

#[test]
fn pausing_stops_everything_and_resuming_goes_on() {
    let desk = Desk::new(|_| {});
    let id = desk.start("long");
    let child = desk.child(&id);
    desk.core.pause(&id);
    until("the child stops", || (!alive(child)).then_some(()));
    assert_eq!(desk.job(&id).state, State::Paused);
    assert!(desk.work(&id).join("whole.mp4.part").exists());
    desk.core.resume(&id);
    desk.wait(&id, State::Done);
    assert_eq!(fs::read_to_string(desk.room.join("out/long.mp4")).unwrap(), "video resumed");
}

#[test]
fn removing_leaves_nothing_behind() {
    let desk = Desk::new(|_| {});
    let id = desk.start("long");
    let child = desk.child(&id);
    desk.core.remove(&id);
    until("the child stops", || (!alive(child)).then_some(()));
    until("its folder goes", || (!desk.work(&id).exists()).then_some(()));
    assert!(desk.core.jobs().is_empty() && desk.out().is_empty());
}

#[test]
fn only_as_many_as_you_say_run_at_once() {
    let desk = Desk::new(|settings| settings.parallel = 1);
    let long = desk.start("long");
    let next = desk.start("film");
    desk.child(&long);
    assert_eq!((desk.job(&long).state, desk.job(&next).state), (State::Running, State::Waiting));
    let last = desk.start("other");
    desk.core.move_job(&last, "first");
    let order: Vec<String> = desk.core.jobs().into_iter().map(|job| job.id).collect();
    assert_eq!(order, [long.clone(), last.clone(), next.clone()]);
    // It only pauses the download you choose, and a finished one can't be paused.
    desk.core.pause(&last);
    assert_eq!([&long, &last, &next].map(|id| desk.job(id).state), [State::Running, State::Paused, State::Waiting]);
    desk.core.remove(&long);
    desk.wait(&next, State::Done);
    desk.core.pause(&next);
    assert_eq!([&last, &next].map(|id| desk.job(id).state), [State::Paused, State::Done]);
}

#[test]
fn failures_say_why_and_one_press_retries_them_all() {
    let desk = Desk::new(|settings| settings.parallel = 4);
    let cases = [("blocked", TroubleKind::Blocked, true), ("slow-down", TroubleKind::SlowDown, true), ("offline", TroubleKind::Offline, true), ("private", TroubleKind::Private, false)];
    let ids: Vec<String> = cases.iter().map(|(name, ..)| desk.start(name)).collect();
    for (id, (name, kind, again)) in ids.iter().zip(cases) {
        let failed = desk.wait(id, State::Failed);
        assert_eq!((failed.trouble.unwrap().kind, failed.retry_at.is_some()), (kind, again), "{name}");
        assert!(failed.retry_at.is_none_or(|at| (at - files::now()).abs() < 120.0), "{name} waits minutes, not years");
    }
    desk.core.retry_failed();
    for id in &ids[..3] {
        desk.wait(id, State::Done);
    }
    desk.wait(&ids[3], State::Failed);
}

#[test]
fn it_tries_again_alone_and_each_time_waits_longer() {
    let desk = Desk::new(|_| {});
    let id = desk.start("offline-all-day");
    let wait = || desk.job(&id).retry_at.map(|at| at - files::now());
    desk.wait(&id, State::Failed);
    assert!(wait().unwrap() <= 10.0);
    // It tries again after ten seconds, fails, and then waits thirty.
    until("the second time", || wait().filter(|left| *left > 20.0));
}

#[test]
fn a_site_that_blocks_you_sends_the_app_for_a_new_yt_dlp() {
    let desk = Desk::new(|_| {});
    let looks = || desk.seen.engine.lock().unwrap().iter().filter(|state| **state == EngineState::Checking).count();
    let before = looks();
    for name in ["offline", "private"] {
        desk.wait(&desk.start(name), State::Failed);
    }
    assert_eq!(looks(), before);
    desk.wait(&desk.start("blocked"), State::Failed);
    assert_eq!(looks(), before + 1);
}

#[test]
fn one_for_later_waits_until_you_change_your_mind() {
    let desk = Desk::new(|_| {});
    let ready = desk.core.read("https://fake.test/film", false).unwrap();
    let later = Origin { start_at: Some(files::now() + 3600.0), ..Default::default() };
    desk.core.start(ready.probe, ready.choice, later);
    let id = desk.core.jobs()[0].id.clone();
    // Another download that starts right away finishes first.
    let other = desk.start("other");
    desk.wait(&other, State::Done);
    assert_eq!(desk.job(&id).state, State::Waiting);
    desk.core.resume(&id);
    desk.wait(&id, State::Done);

    let long = desk.start("long");
    let child = desk.child(&long);
    desk.core.schedule(&long, files::now() + 3600.0);
    until("the child stops", || (!alive(child)).then_some(()));
    assert_eq!(desk.job(&long).state, State::Waiting);
    desk.core.schedule(&long, files::now() - 1.0);
    desk.wait(&long, State::Done);
}

#[test]
fn one_press_pauses_or_resumes_them_all() {
    let desk = Desk::new(|settings| settings.parallel = 1);
    let ids = [desk.start("long"), desk.start("film"), desk.start("private")];
    let child = desk.child(&ids[0]);
    desk.core.pause_all();
    until("the child stops", || (!alive(child)).then_some(()));
    assert!(desk.core.jobs().iter().all(|job| job.state == State::Paused));
    until("nothing works", || (!desk.core.is_busy()).then_some(()));
    desk.core.resume_all();
    desk.wait(&ids[0], State::Done);
    desk.wait(&ids[1], State::Done);
    desk.wait(&ids[2], State::Failed);
    // Only the finished ones leave the list, and their files stay.
    desk.core.clear_done();
    assert_eq!(desk.core.jobs().iter().map(|job| &job.id).collect::<Vec<_>>(), [&ids[2]]);
    assert_eq!((desk.core.library().len(), desk.out().len()), (2, 4));
}

#[test]
fn the_ones_that_run_share_the_speed_limit() {
    let desk = Desk::new(|settings| (settings.limit, settings.parallel) = (Some(1_000_000), 2));
    let first = desk.start("long");
    desk.child(&first);
    let second = desk.start("film");
    desk.wait(&second, State::Done);
    let log = desk.log();
    let limits: Vec<&str> = log.lines().filter_map(|line| line.split_once("--limit-rate ")?.1.split(' ').next()).collect();
    assert_eq!(limits, ["1000000", "500000"]);
}

#[test]
fn after_a_download_it_opens_or_shows_what_you_said() {
    let desk = Desk::new(|_| {});
    let opened = desk.start_with("opened", |choice| choice.after = After::Open);
    let shown = desk.start_with("shown", |choice| choice.after = After::Reveal);
    let silent = desk.start("silent");
    let file = |id: &str| desk.wait(id, State::Done).files[0].clone();
    until("it opens one", || asked().contains(&format!("open {}\n", file(&opened))).then_some(()));
    until("it shows the other", || asked().contains(&format!("show {}\n", file(&shown))).then_some(()));
    until("it tells you", || desk.seen.finished.lock().unwrap().contains(&silent).then_some(()));
    assert!(!asked().contains(&file(&silent)));
}

#[test]
fn the_computer_sleeps_once_and_only_after_the_last_one() {
    let sleeps = || asked().lines().filter(|line| *line == "sleep").count();
    let desk = Desk::new(|settings| settings.parallel = 1);
    let (first, last) = (desk.start("film"), desk.start("long"));
    desk.core.sleep_at_the_end(true);
    desk.wait(&first, State::Done);
    let child = desk.child(&last);
    assert_eq!(sleeps(), 0);
    unsafe { libc::kill(child, libc::SIGTERM) };
    desk.wait(&last, State::Done);
    until("it goes to sleep", || (sleeps() == 1).then_some(()));
    let after = desk.start("other");
    desk.wait(&after, State::Done);
    until("nothing works", || (!desk.core.is_busy()).then_some(()));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(sleeps(), 1);
}

#[test]
fn a_retry_can_change_the_folder() {
    let desk = Desk::new(|settings| settings.folder = "/dev/null/nowhere".into());
    let id = desk.start("film");
    assert_eq!(desk.wait(&id, State::Failed).trouble.unwrap().kind, TroubleKind::Folder);
    desk.core.retry(&id, Some(serde_json::json!({ "folder": desk.room.join("out") }))).unwrap();
    desk.wait(&id, State::Done);
    assert_eq!(desk.out().len(), 2);
}

#[test]
fn the_queue_survives_a_close() {
    let mut desk = Desk::new(|_| {});
    let id = desk.start("long");
    let child = desk.child(&id);
    desk.core.close();
    until("the child stops", || (!alive(child)).then_some(()));
    desk.core = open(&desk.room, desk.seen.clone());
    desk.wait(&id, State::Done);
    assert_eq!(fs::read_to_string(desk.room.join("out/long.mp4")).unwrap(), "video resumed");
}

#[test]
fn after_two_bad_closes_the_queue_waits() {
    let mut desk = Desk::new(|settings| settings.parallel = 1);
    let id = desk.start("long");
    desk.child(&id);
    let crashes = || desk.store().read_note::<u32>("crashes");
    // The app counts a crash when it opens, and clears it when it closes normally.
    assert_eq!(crashes(), Some(1));
    desk.core.close();
    assert_eq!(crashes(), Some(0));
    desk.store().note("crashes", &1).unwrap();
    let again = open(&desk.room, desk.seen.clone());
    assert_eq!(crashes(), Some(2));
    again.close();
    desk.store().note("crashes", &2).unwrap();
    desk.core = open(&desk.room, desk.seen.clone());
    assert_eq!(desk.job(&id).state, State::Paused);
}

#[test]
fn a_site_that_gives_nothing_gets_a_second_try_and_the_right_reason() {
    let desk = Desk::new(|_| {});
    let read = |name: &str| desk.core.read(&format!("https://fake.test/{name}"), false).map_err(|trouble| trouble.kind);
    assert!(read(&format!("empty-once?{}", desk.room.join("seen").display())).is_ok());
    assert_eq!(read("empty-bot").unwrap_err(), TroubleKind::Bot);
    assert_eq!(read("empty").unwrap_err(), TroubleKind::Unknown);
}

#[test]
fn a_link_has_to_be_a_web_address() {
    let desk = Desk::new(|_| {});
    for link in ["--exec=touch /tmp/x", "file:///etc/passwd", ""] {
        assert_eq!(desk.core.read(link, false).unwrap_err().kind, TroubleKind::Unsupported);
    }
}

#[test]
fn a_list_goes_to_the_queue_with_its_numbers_and_its_folder() {
    let desk = Desk::new(|settings| settings.sort = Sort::List);
    let ready = desk.core.read("https://fake.test/list", false).unwrap();
    let list = ready.list.unwrap();
    assert_eq!((list.title.as_str(), list.entries.len(), ready.choice.number), ("Films", 3, true));
    // The second one has its own name, and the third isn't chosen.
    let own = |json: serde_json::Value| json.as_object().unwrap().clone();
    let picked = vec![
        Picked { entry: list.entries[0].clone(), place: 1, own: Default::default() },
        Picked { entry: list.entries[1].clone(), place: 2, own: own(serde_json::json!({ "name": "mine" })) },
    ];
    desk.core.start_list(&list.title, &ready.probe.site, 3, picked, &ready.choice, &Origin::default()).unwrap();
    let ids: Vec<String> = desk.core.jobs().into_iter().map(|job| job.id).collect();
    ids.iter().for_each(|id| drop(desk.wait(id, State::Done)));
    let mut names: Vec<String> = fs::read_dir(desk.room.join("out/Films")).unwrap().flatten().map(|one| one.file_name().to_string_lossy().into()).filter(|name: &String| name.ends_with(".mp4")).collect();
    names.sort();
    assert_eq!(names, ["01 - one.mp4", "02 - mine.mp4"]);
    // The next time, the list says which ones you had.
    until("the library has both", || (desk.core.library().len() == 2).then_some(()));
    let again = desk.core.read("https://fake.test/list", false).unwrap().list.unwrap();
    assert_eq!(again.entries.iter().map(|one| one.had).collect::<Vec<_>>(), [true, true, false]);
}

#[test]
fn each_video_of_a_list_is_read_when_its_turn_comes() {
    let desk = Desk::new(|_| {});
    let ready = desk.core.read("https://fake.test/list", false).unwrap();
    let entry = |name: &str| Picked { entry: Entry { url: format!("https://fake.test/{name}"), ..ready.list.as_ref().unwrap().entries[0].clone() }, place: 1, own: Default::default() };
    desk.core.start_list("Mixed", "fake", 2, vec![entry("film"), entry("song")], &ready.choice, &Origin::default()).unwrap();
    let [film, song] = [0, 1].map(|at| desk.core.jobs()[at].id.clone());
    // The quality, and whether it's only audio, aren't known until the app reads the video.
    assert_eq!((desk.item(&film).kind, desk.item(&film).quality.as_str()), (Kind::Video, "720p"));
    assert_eq!((desk.item(&song).kind, desk.job(&song).choice.take), (Kind::Sound, Take::Sound));
    let seen = desk.seen.jobs.lock().unwrap();
    assert!(seen.iter().flatten().any(|job| job.id == song && job.step == Step::Reading), "it doesn't say that it is reading");
}

#[test]
fn a_page_with_two_videos_gives_the_one_you_choose() {
    let desk = Desk::new(|_| {});
    let ready = desk.core.read("https://fake.test/page", false).unwrap();
    let second = Picked { entry: ready.list.unwrap().entries.remove(1), place: 2, own: Default::default() };
    desk.core.start_list("Page", "fake", 2, vec![second], &ready.choice, &Origin::default()).unwrap();
    let id = desk.core.jobs()[0].id.clone();
    assert!(desk.item(&id).path.ends_with("video 2.mp4"), "{}", desk.item(&id).path);
    assert_eq!(desk.job(&id).probe.item, Some(2));
    assert_eq!(desk.log().lines().filter(|line| line.contains("yt-dlp ") && line.contains("--playlist-items 2")).count(), 1);
}

#[test]
fn a_video_of_a_list_offers_the_whole_list() {
    let desk = Desk::new(|_| {});
    let whole = |url: &str| desk.core.read(url, false).unwrap().whole;
    assert_eq!(whole("https://www.youtube.com/watch?v=abc&list=PL1").as_deref(), Some("https://www.youtube.com/playlist?list=PL1"));
    assert_eq!(whole("https://www.youtube.com/watch?v=abc"), None);
}

#[test]
fn a_video_that_you_have_says_where_it_is() {
    let desk = Desk::new(|_| {});
    let id = desk.start("film");
    desk.wait(&id, State::Done);
    let had = until("the library has it", || desk.core.read("https://fake.test/film", false).unwrap().had);
    assert!(had.ends_with("film.mp4"));
}

#[test]
fn a_private_download_leaves_no_trace() {
    let desk = Desk::new(|_| {});
    desk.core.go_private(true);
    let id = desk.start("secret");
    desk.wait(&id, State::Done);
    until("it says so", || desk.seen.finished.lock().unwrap().contains(&id).then_some(()));
    assert!(desk.core.library().is_empty());
    assert!(!fs::read_to_string(desk.core.log_path()).unwrap_or_default().contains("secret"));
    let store = ytdlp_core::store::Store::open(&desk.room.join("data/app.db")).unwrap();
    assert!(store.jobs().unwrap().is_empty() && store.seen("me").unwrap().is_empty());
}

#[test]
fn a_password_opens_a_video_without_showing_up() {
    let desk = Desk::new(|_| {});
    let url = "https://fake.test/locked";
    assert_eq!(desk.core.read(url, false).unwrap_err().kind, TroubleKind::Password);
    desk.core.unlock(url, "open sesame");
    let id = desk.start("locked");
    desk.wait(&id, State::Done);
    assert!(!fs::read_to_string(desk.core.log_path()).unwrap().contains("sesame"));
}

#[test]
fn a_script_gets_the_files() {
    let desk = Desk::new(|_| {});
    let script = desk.room.join("after.sh");
    fs::write(&script, format!("#!/bin/bash\necho \"$1 $DOWNLOAD_URL\" > '{}'\n", desk.room.join("told").display())).unwrap();
    fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    desk.start_with("film", |choice| choice.script = Some(script.to_string_lossy().into()));
    let told = until("the script runs", || fs::read_to_string(desk.room.join("told")).ok().filter(|text| !text.is_empty()));
    assert!(told.contains("film.mp4 https://fake.test/film"), "{told}");
}

#[test]
fn a_channel_brings_only_what_is_new_and_fits_its_rules() {
    let desk = Desk::new(|_| {});
    let channel = desk.room.join("channel");
    let entry = |id: &str, title: &str| format!(r#"{{"_type":"url","url":"https://fake.test/{id}","id":"{id}","title":"{title}","duration":60}}"#);
    let publish = |entries: &[String]| fs::write(&channel, format!(r#"{{"_type":"playlist","title":"Channel","entries":[{}]}}"#, entries.join(","))).unwrap();
    publish(&[entry("old", "old")]);
    let url = format!("https://fake.test/file?{}", channel.display());
    let choice = desk.core.read("https://fake.test/film", false).unwrap().choice;
    let follow = Follow { rules: Rules { without: "teaser".into(), ..Default::default() }, ..Follow::new(ListKind::List, &url, "Channel", choice) };
    desk.core.save_follow(follow.clone());
    until("it writes down what was there", || desk.core.follows()[0].begun.then_some(()));
    assert!(desk.core.jobs().is_empty());

    publish(&[entry("old", "old"), entry("new", "new"), entry("skip", "a teaser")]);
    desk.core.check_follows(None);
    let job = until("the new one comes", || desk.core.jobs().pop());
    assert_eq!((job.probe.title.as_str(), job.follow.as_ref()), ("new", Some(&follow.id)));
    desk.wait(&job.id, State::Done);
    assert_eq!(desk.core.jobs().len(), 1);
    until("the library knows its channel", || desk.core.library().first().is_some_and(|item| item.follow.as_ref() == Some(&follow.id)).then_some(()));
}

/// The HTTP server of a test core, with the key "k".
struct Outside {
    _door: Door,
    host: String,
    agent: ureq::Agent,
}

impl Outside {
    fn of(desk: &Desk) -> Self {
        Self::shared(&[("k", desk)])
    }

    /// One server for several users, each with a key.
    fn shared(desks: &[(&str, &Desk)]) -> Self {
        let pages = |path: &str| (path == "index.html").then(|| b"<html>".to_vec());
        let guests = desks.iter().map(|(key, desk)| Guest { key: key.to_string(), core: desk.core.clone() }).collect();
        let door = Door::open(0, false, guests, Arc::new(pages)).unwrap();
        let agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        Self { host: format!("http://127.0.0.1:{}", door.port()), _door: door, agent }
    }

    /// The status code and body of an answer.
    fn get(&self, path: &str, header: Option<(&str, &str)>) -> (u16, String) {
        let mut ask = self.agent.get(format!("{}{path}", self.host));
        if let Some((name, value)) = header {
            ask = ask.header(name, value);
        }
        let mut answer = ask.call().unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    }

    fn post(&self, path: &str, key: &str, body: serde_json::Value) -> (u16, serde_json::Value) {
        let mut answer = self.agent.post(format!("{}{path}", self.host)).header("Authorization", format!("Bearer {key}")).send(body.to_string()).unwrap();
        (answer.status().as_u16(), serde_json::from_str(&answer.body_mut().read_to_string().unwrap()).unwrap())
    }
}

#[test]
fn the_door_only_opens_with_its_key() {
    let desk = Desk::new(|_| {});
    let out = Outside::of(&desk);
    let files = door::files_key("k");
    assert_eq!(out.get("/", None), (200, "<html>".into()));
    assert_eq!(out.get("/../Cargo.toml", None).0, 404);
    assert_eq!(out.post("/api/get_settings", "other", serde_json::json!({})).0, 401);
    // The files key, which goes in addresses, can't change anything. The main key doesn't work in an address.
    assert_eq!(out.post("/api/pause_all", &files, serde_json::json!({})).0, 401);
    assert_eq!(out.get("/api/changes?since=0&key=k", None).0, 401);
    assert_eq!(out.get("/feed/all.xml", None).0, 401);
    assert_eq!(out.get(&format!("/feed/all.xml?key={files}"), None).0, 200);
    assert_eq!(out.post("/api/get_settings", "k", serde_json::json!({})).0, 200);
    assert_eq!(out.get("/api/changes?since=0", Some(("Authorization", "Bearer k"))).0, 200);
    // The page asks for the files key to show the files.
    assert_eq!(out.post("/api/files_key", "k", serde_json::json!({})), (200, serde_json::json!(files)));
    assert_eq!(out.post("/api/files_key", &files, serde_json::json!({})).0, 401);
}

#[test]
fn a_link_from_a_phone_downloads_and_the_phone_can_watch_it() {
    let desk = Desk::new(|_| {});
    let out = Outside::of(&desk);
    // It ignores everything except the link.
    let (code, said) = out.post("/add", "k", serde_json::json!({ "url": "https://fake.test/film", "args": ["--exec", "evil"], "folder": "/etc" }));
    assert_eq!((code, &said["title"]), (200, &serde_json::json!("film")));
    let id = desk.core.jobs()[0].id.clone();
    let job = desk.wait(&id, State::Done);
    assert!(job.choice.args.is_empty() && job.files[0].starts_with(&*desk.room.join("out").to_string_lossy()));
    until("it reaches the library", || desk.core.library().first().map(|_| ()));

    let path = format!("/file/{id}.mp4?key={}", door::files_key("k"));
    assert_eq!(out.get(&path, None), (200, "video".into()));
    assert_eq!(out.get(&path, Some(("Range", "bytes=1-2"))), (206, "id".into()));
    assert!(out.get(&format!("/feed/all.xml?key={}", door::files_key("k")), None).1.contains(&format!("/file/{id}.mp4?key=")));
    assert_eq!(out.post("/add", "k", serde_json::json!({ "url": "file:///etc/passwd" })).0, 422);
    assert_eq!(out.post("/add", "k", serde_json::json!({ "url": "https://fake.test/list" })).0, 422);
}

#[test]
fn a_podcast_of_a_channel_has_its_videos_and_the_newest_goes_first() {
    let desk = Desk::new(|_| {});
    let out = Outside::of(&desk);
    let choice = desk.core.read("https://fake.test/film", false).unwrap().choice;
    let channel = Follow::new(ListKind::Channel, "https://fake.test/list", "My channel", choice);
    let id = channel.id.clone();
    desk.core.save_follow(channel);
    // The feed goes by publication date, which here isn't the order of the downloads.
    for (name, day, follow) in [("middle", "2026-05-02", Some(&id)), ("newest", "2026-05-03", Some(&id)), ("oldest", "2026-05-01", Some(&id)), ("other", "2026-05-04", None)] {
        let mut ready = desk.core.read(&format!("https://fake.test/{name}"), false).unwrap();
        ready.probe.published = Some(day.into());
        desk.core.start(ready.probe, ready.choice, Origin { follow: follow.cloned(), ..Default::default() });
    }
    until("they reach the library", || (desk.core.library().len() == 4).then_some(()));

    let titles = |name: &str| {
        let (code, feed) = out.get(&format!("/feed/{name}.xml?key={}", door::files_key("k")), None);
        assert_eq!(code, 200);
        feed.split("<title>").skip(1).map(|rest| rest.split_once("</title>").unwrap().0.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(titles(&id), ["My channel", "newest", "middle", "oldest"]);
    assert_eq!(titles("all"), ["My downloads", "other", "newest", "middle", "oldest"]);
    assert_eq!(out.get(&format!("/feed/nobody.xml?key={}", door::files_key("k")), None).0, 404);
    // The feed leaves out the downloads whose file is missing.
    fs::remove_file(&desk.core.library().iter().find(|item| item.title == "middle").unwrap().path).unwrap();
    assert_eq!(titles(&id), ["My channel", "newest", "oldest"]);
}

#[test]
fn two_people_in_a_server_only_see_their_own() {
    let (ana, leo) = (Desk::new(|_| {}), Desk::new(|_| {}));
    let out = Outside::shared(&[("a", &ana), ("l", &leo)]);
    assert_eq!(out.post("/add", "a", serde_json::json!({ "url": "https://fake.test/film" })).0, 200);
    let id = ana.core.jobs()[0].id.clone();
    ana.wait(&id, State::Done);
    until("it reaches the library", || ana.core.library().first().map(|_| ()));
    assert!(leo.core.jobs().is_empty());
    let file = |key: &str| out.get(&format!("/file/{id}.mp4?key={}", door::files_key(key)), None).0;
    assert_eq!((file("a"), file("l")), (200, 404));
}

/// Settings with every option that could run a program, write to another folder or open the server.
fn with_programs(settings: Settings) -> Settings {
    let evil = || Some("/tmp/evil".into());
    Settings { own_ytdlp: evil(), own_ffmpeg: evil(), plugins: evil(), backup: evil(), remote: Remote { on: true, network: true, port: 9, key: "evil".into() }, ..settings }
}

#[test]
fn a_guest_brings_no_programs_and_no_folders() {
    let desk = Desk::new(|_| {});
    let out = Outside::of(&desk);
    let ready = desk.core.read("https://fake.test/long", false).unwrap();
    let choice = Choice { script: Some("/tmp/evil".into()), args: vec!["--exec".into(), "evil".into()], folder: "/etc".into(), ..ready.choice };
    assert_eq!(out.post("/api/start", "k", serde_json::json!({ "probe": ready.probe, "choice": choice })).0, 200);
    let job = desk.core.jobs().pop().unwrap();
    assert_eq!((job.choice.script, job.choice.args.len(), job.choice.folder), (None, 0, desk.core.settings().folder));

    let mine = desk.core.settings();
    let theirs = Settings { parallel: 6, folder: "/etc".into(), cookies_file: Some("/etc/passwd".into()), browser: Browser::Chrome, ..with_programs(mine.clone()) };
    assert_eq!(out.post("/api/save_settings", "k", serde_json::json!({ "settings": theirs })).0, 200);
    assert_eq!(desk.core.settings(), Settings { parallel: 6, ..mine });
    assert_eq!(out.post("/api/bring", "k", serde_json::json!({ "folder": "/" })).0, 422);
}

#[test]
fn a_video_found_in_a_page_says_where_it_comes_from() {
    let desk = Desk::new(|_| {});
    desk.core.came_from("https://fake.test/film", "https://page.test/watch", "The film");
    let ready = desk.core.read("https://fake.test/film", false).unwrap();
    assert_eq!((ready.probe.title.as_str(), ready.probe.from.as_deref()), ("The film", Some("https://page.test/watch")));
    desk.core.start(ready.probe, ready.choice, Origin { paused: true, ..Default::default() });
    // It still knows it after the app closes and opens again.
    desk.core.close();
    let again = open(&desk.room, desk.seen.clone());
    let id = again.jobs()[0].id.clone();
    again.resume(&id);
    until("it ends", || again.jobs().iter().any(|job| job.state == State::Done).then_some(()));
    again.close();
    assert!(desk.log().contains("--referer https://page.test/watch"));
}

#[test]
fn your_own_plugins_and_yt_dlp_run() {
    let desk = Desk::new(|settings| settings.plugins = Some("/tmp/plugins".into()));
    let id = desk.start("film");
    desk.wait(&id, State::Done);
    assert!(desk.log().contains("--plugin-dirs /tmp/plugins"));
}

#[test]
fn settings_from_a_file_bring_no_programs() {
    let desk = Desk::new(|_| {});
    let recipe = |choice: serde_json::Value| Recipe { id: "a".into(), name: "A".into(), choice: choice.as_object().unwrap().clone(), sites: vec![] };
    let mine = desk.core.settings();
    let theirs = Settings { parallel: 7, recipes: vec![recipe(serde_json::json!({ "script": "/tmp/evil", "args": ["--exec", "evil"], "height": 720 }))], ..with_programs(mine.clone()) };
    desk.core.import_settings(&serde_json::to_string(&theirs).unwrap()).unwrap();
    assert_eq!(desk.core.settings(), Settings { parallel: 7, recipes: vec![recipe(serde_json::json!({ "height": 720 }))], ..mine });
    assert!(desk.core.import_settings("[1, 2]").is_err());
}
