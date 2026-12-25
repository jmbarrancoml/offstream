//! What happens to your files after the download, and what the app does with the channels that you follow.

mod desk;

use desk::{Desk, names, until};
use std::fs;
use std::path::PathBuf;
use ytdlp_core::types::*;

/// Finds one by its title.
fn titled(desk: &Desk, title: &str) -> Item {
    desk.core.library().into_iter().find(|item| item.title == title).unwrap()
}

#[test]
fn a_file_that_somebody_moved_says_so_until_it_comes_back() {
    let desk = Desk::new(|_| {});
    let id = desk.start("film");
    desk.wait(&id, State::Done);
    let (here, there) = (PathBuf::from(desk.item(&id).path), desk.room.join("film.mp4"));
    fs::rename(&here, &there).unwrap();
    desk.core.look_again();
    assert!(desk.item(&id).missing);
    // A new download of the same video doesn't say that you have it.
    assert_eq!(desk.core.read("https://fake.test/film", false).unwrap().had, None);
    fs::rename(&there, &here).unwrap();
    assert!(!desk.item(&id).missing);
}

#[test]
fn the_app_only_opens_files_that_it_downloaded() {
    let desk = Desk::new(|_| {});
    let id = desk.start("film");
    let files = desk.wait(&id, State::Done).files;
    assert!(files.iter().all(|file| desk.core.knows(file)));
    assert!(!desk.core.knows("/etc/passwd") && !desk.core.knows(&desk.core.log_path().to_string_lossy()));
    desk.item(&id);
    desk.core.clear_done();
    assert!(desk.core.knows(&files[1]), "the library knows it too");
}

#[test]
fn reads_what_they_say_from_the_subtitles() {
    let desk = Desk::new(|_| {});
    let id = desk.start("film");
    desk.wait(&id, State::Done);
    let subtitles = desk.item(&id).files[1].clone();
    fs::write(subtitles, "1\n00:00:01,000 --> 00:00:02,500\nhello\n").unwrap();
    let lines = desk.core.transcript(&id);
    assert_eq!((lines.len(), lines[0].from, lines[0].to, lines[0].words.as_str()), (1, 1.0, 2.5, "hello"));
    assert!(desk.core.transcript("nobody").is_empty());
}

#[test]
fn brings_a_folder_once_and_knows_what_you_had() {
    let desk = Desk::new(|_| {});
    let mine = desk.room.join("mine/2026");
    fs::create_dir_all(&mine).unwrap();
    for name in ["Bunny [aqz-KE-bpKQ].mp4", "Bunny [aqz-KE-bpKQ].en.srt", "song.MP3", "notes.txt"] {
        fs::write(mine.join(name), "abc").unwrap();
    }
    let folder = desk.room.join("mine");
    assert_eq!((desk.core.bring(&folder), desk.core.bring(&folder)), (2, 0));
    let bunny = titled(&desk, "Bunny");
    assert_eq!((bunny.url.as_str(), bunny.files.len(), bunny.kind, bunny.bytes), ("https://www.youtube.com/watch?v=aqz-KE-bpKQ", 2, Kind::Video, 3));
    assert_eq!(titled(&desk, "song").kind, Kind::Sound);
    assert!(desk.store().seen("me").unwrap().contains(&bunny.key));
}

#[test]
fn says_which_originals_are_gone() {
    let desk = Desk::new(|_| {});
    let mark = desk.room.join("gone");
    let (gone, here) = (desk.start(&format!("gone-when?{}", mark.display())), desk.start("film"));
    desk.wait(&gone, State::Done);
    desk.wait(&here, State::Done);
    desk.item(&here);
    fs::write(&mark, "").unwrap();
    desk.core.check_originals();
    until("it notices", || desk.item(&gone).gone.then_some(()));
    assert!(!desk.item(&here).gone);
    fs::remove_file(&mark).unwrap();
    desk.core.check_originals();
    until("it comes back", || (!desk.item(&gone).gone).then_some(()));
}

// ---- What you follow

/// A channel in a file that the tests can change.
struct Channel {
    file: PathBuf,
}

impl Channel {
    fn of(desk: &Desk) -> Self {
        let channel = Self { file: desk.room.join("channel") };
        channel.publish(&[]);
        channel
    }

    fn url(&self) -> String {
        format!("https://fake.test/file?{}", self.file.display())
    }

    /// The newest go first, as in a real channel.
    fn publish(&self, titles: &[&str]) {
        let entries: Vec<_> = titles.iter().map(|title| serde_json::json!({ "_type": "url", "url": format!("https://fake.test/{title}"), "id": title, "title": title, "duration": 60 })).collect();
        fs::write(&self.file, serde_json::json!({ "_type": "playlist", "title": "Channel", "entries": entries }).to_string()).unwrap();
    }

    /// Follows it, with the videos that it has now already seen.
    fn follow(&self, desk: &Desk, change: impl FnOnce(&mut Follow)) -> String {
        let choice = desk.core.read("https://fake.test/film", false).unwrap().choice;
        let mut follow = Follow::new(ListKind::Channel, &self.url(), "Channel", choice);
        change(&mut follow);
        let id = follow.id.clone();
        desk.core.save_follow(follow);
        until("it writes down what was there", || desk.core.follows()[0].begun.then_some(()));
        id
    }
}

/// Looks now, and waits until the look ends.
fn look(desk: &Desk) -> Follow {
    desk.core.check_follows(None);
    until("it looks", || desk.core.follows().pop().filter(|follow| follow.checked > 0.0))
}

fn queue(desk: &Desk) -> Vec<String> {
    desk.core.jobs().into_iter().map(|job| job.probe.title).collect()
}

#[test]
fn a_channel_goes_from_the_oldest_and_stops_at_the_limit_of_the_day() {
    let desk = Desk::new(|_| {});
    let channel = Channel::of(&desk);
    channel.follow(&desk, |follow| follow.rules.per_day = Some(2));
    channel.publish(&["three", "two", "one"]);
    assert_eq!(look(&desk).today, 2);
    assert_eq!(queue(&desk), ["one", "two"]);
    // The next look of the same day leaves the third for tomorrow, without losing it.
    look(&desk);
    assert_eq!(queue(&desk).len(), 2);
    let yesterday = Follow { counted: "2020-01-01".into(), ..desk.core.follows().remove(0) };
    desk.core.save_follow(yesterday);
    look(&desk);
    assert_eq!(queue(&desk), ["one", "two", "three"]);
}

#[test]
fn a_rule_looks_again_when_the_video_says_more() {
    let desk = Desk::new(|_| {});
    let channel = Channel::of(&desk);
    channel.follow(&desk, |follow| follow.rules.shortest = Some(30.0));
    channel.publish(&["film", "other"]);
    // The channel says that they last a minute, and each video says ten seconds.
    assert_eq!(look(&desk).today, 2);
    until("they leave the queue", || queue(&desk).is_empty().then_some(()));
    assert!(desk.core.library().is_empty() && desk.out().is_empty());
}

#[test]
fn the_videos_that_you_take_with_a_new_channel_are_of_the_channel() {
    let desk = Desk::new(|_| {});
    let channel = Channel::of(&desk);
    channel.publish(&["two", "one"]);
    let id = channel.follow(&desk, |_| {});
    let ready = desk.core.read(&channel.url(), false).unwrap();
    let picked = ready.list.unwrap().entries.into_iter().zip(1..).map(|(entry, place)| Picked { entry, place, own: Default::default() }).collect();
    desk.core.start_list("Channel", "fake", 2, picked, &ready.choice, &Origin { follow: Some(id.clone()), ..Default::default() }).unwrap();
    until("the library has them", || (desk.core.library().len() == 2).then_some(()));
    assert!(desk.core.library().iter().all(|item| item.follow.as_ref() == Some(&id)));
    // The next look doesn't bring them again.
    look(&desk);
    assert_eq!(queue(&desk).len(), 2);
}

#[test]
fn a_channel_that_fails_says_why_and_a_paused_one_rests() {
    let desk = Desk::new(|_| {});
    let channel = Channel::of(&desk);
    let id = channel.follow(&desk, |_| {});
    let away = desk.room.join("away");
    fs::rename(&channel.file, &away).unwrap();
    assert!(look(&desk).trouble.is_some());
    fs::rename(&away, &channel.file).unwrap();
    channel.publish(&["new"]);
    desk.core.save_follow(Follow { paused: true, checked: 0.0, ..desk.core.follows().remove(0) });
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(queue(&desk).is_empty());
    desk.core.save_follow(Follow { paused: false, ..desk.core.follows().remove(0) });
    until("it takes the new one", || (queue(&desk) == ["new"]).then_some(()));
    assert_eq!(look(&desk).trouble, None);
    desk.core.unfollow(&id);
    assert!(desk.core.follows().is_empty());
}

#[test]
fn a_channel_keeps_the_newest_and_the_ones_you_protect() {
    let desk = Desk::new(|settings| settings.parallel = 1);
    let channel = Channel::of(&desk);
    let id = channel.follow(&desk, |follow| follow.quiet = true);
    channel.publish(&["three", "two", "one"]);
    look(&desk);
    let ids: Vec<String> = desk.core.jobs().into_iter().map(|job| job.id).collect();
    ids.iter().for_each(|id| drop(desk.wait(id, State::Done)));
    until("the library has them", || (desk.core.library().len() == 3).then_some(()));
    assert!(desk.seen.finished.lock().unwrap().is_empty(), "a quiet channel says nothing");
    desk.core.protect(&titled(&desk, "one").id, true);
    // The dates of the files tell which is the newest, and these three are of the same second.
    for (title, finished) in [("one", 1), ("two", 2), ("three", 3)] {
        desk.store().save_item(&Item { finished, ..titled(&desk, title) }).unwrap();
    }
    let follow = desk.core.follows().remove(0);
    desk.core.save_follow(Follow { keep: Keep { count: Some(1), days: None }, ..follow });
    look(&desk);
    until("it cleans", || (desk.core.library().len() == 2).then_some(()));
    assert_eq!(names(&desk.room.join("out")), ["one.en.srt", "one.mp4", "three.en.srt", "three.mp4"]);
    assert!(desk.core.library().iter().all(|item| item.follow.as_ref() == Some(&id)));
    // What it throws away doesn't come back in the next look.
    look(&desk);
    assert!(!queue(&desk).contains(&"two".to_string()));
}

#[test]
fn takes_your_subscriptions_once() {
    let desk = Desk::new(|_| {});
    let choice = desk.core.read("https://fake.test/film", false).unwrap().choice;
    let text = "Channel Id,Channel Url,Channel Title\nUCaaa,http://www.youtube.com/channel/UCaaa,Ana\nUCbbb,http://www.youtube.com/channel/UCbbb,\"Leo, the cook\"\n";
    assert_eq!((desk.core.follow_file(text, &choice), desk.core.follow_file(text, &choice)), (2, 0));
    let titles: Vec<String> = desk.core.follows().into_iter().map(|follow| follow.title).collect();
    assert!(titles.contains(&"Leo, the cook".to_string()), "{titles:?}");
}
