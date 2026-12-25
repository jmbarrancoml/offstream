//! The channels and lists that you follow: what is new in them, what to skip and which old files to delete.

use crate::probe::{self, Found};
use crate::types::*;
use crate::{Core, files, lists};
use std::sync::Arc;
use std::time::Duration;

/// How many of the newest videos to read in each part of a channel. Lists are read whole, because a new video can be anywhere.
const NEWEST: usize = 30;
/// The wait after a check that failed, which is shorter than the usual one.
const AGAIN: f64 = 900.0;

impl Rules {
    fn allow_entry(&self, entry: &Entry) -> bool {
        let kind = match entry.kind {
            EntryKind::Short => !self.no_shorts,
            EntryKind::Live => !self.no_lives,
            EntryKind::Video => true,
        };
        kind && self.allow(&entry.title, entry.duration, entry.published.as_deref())
    }

    /// Whether a video fits the rules. Missing details count as a yes, and the app checks again when it reads the video.
    pub fn allow(&self, title: &str, duration: Option<f64>, published: Option<&str>) -> bool {
        let title = title.to_lowercase();
        let has = |words: &str| words.split(',').map(|word| word.trim().to_lowercase()).filter(|word| !word.is_empty()).any(|word| title.contains(&word));
        let anyone = self.with.split(',').all(|word| word.trim().is_empty());
        (anyone || has(&self.with))
            && !has(&self.without)
            && self.from.as_deref().zip(published).is_none_or(|(from, day)| day >= from)
            && self.shortest.zip(duration).is_none_or(|(least, seconds)| seconds >= least)
            && self.longest.zip(duration).is_none_or(|(most, seconds)| seconds <= most)
    }
}

/// The files that a channel no longer keeps, with the newest first in `items`.
fn too_many(keep: Keep, items: &[&Item], now: f64) -> Vec<String> {
    let old = |item: &Item| keep.days.is_some_and(|days| now - item.finished as f64 > f64::from(days) * 86_400.0);
    let over = |at: usize| keep.count.is_some_and(|count| at >= count as usize);
    items.iter().filter(|item| !item.protected).enumerate().filter(|(at, item)| over(*at) || old(item)).map(|(_, item)| item.id.clone()).collect()
}

impl Core {
    pub fn follows(&self) -> Vec<Follow> {
        self.store.follows().unwrap_or_default()
    }

    fn tell_follows(&self) {
        self.voice.follows(self.follows());
    }

    /// Starts following a channel, or changes how.
    pub fn save_follow(&self, follow: Follow) {
        let _ = self.store.save_follow(&follow);
        self.tell_follows();
        self.wake.notify_all();
    }

    /// Stops following. The files stay.
    pub fn unfollow(&self, id: &str) {
        let _ = self.store.remove_follow(id);
        self.tell_follows();
    }

    /// Checks one of them now, or all.
    pub fn check_follows(&self, id: Option<&str>) {
        for follow in self.follows().into_iter().filter(|follow| id.is_none_or(|id| follow.id == id)) {
            let _ = self.store.save_follow(&Follow { checked: 0.0, ..follow });
        }
        self.wake.notify_all();
    }

    /// Follows each channel of a file with subscriptions, and says how many are new.
    pub fn follow_file(&self, text: &str, choice: &Choice) -> usize {
        let had = self.follows();
        let new: Vec<Follow> = lists::subscriptions(text)
            .into_iter()
            .filter(|(url, _)| !had.iter().any(|follow| follow.url == *url))
            .map(|(url, title)| Follow::new(ListKind::Channel, &url, &title, choice.clone()))
            .collect();
        new.iter().for_each(|follow| drop(self.store.save_follow(follow)));
        self.tell_follows();
        self.wake.notify_all();
        new.len()
    }

    pub(crate) fn keep_follows(self: Arc<Self>) {
        std::thread::spawn(move || {
            loop {
                let every = {
                    let now = self.now();
                    let now = self.wake.wait_timeout(now, Duration::from_secs(20)).unwrap_or_else(|broken| broken.into_inner()).0;
                    if now.closing {
                        return;
                    }
                    f64::from(now.settings.follow_every.max(1)) * 3600.0
                };
                let due = |follow: &Follow| !follow.paused && files::now() - follow.checked > if follow.trouble.is_some() { AGAIN } else { every };
                if let Some(follow) = self.follows().into_iter().find(due) {
                    self.look_for_new(follow);
                }
            }
        });
    }

    fn look_for_new(&self, mut follow: Follow) {
        let most = (follow.kind == ListKind::Channel).then_some(NEWEST);
        let found = self.wait_for_tools().and_then(|(tools, settings)| self.find(&follow.url, None, most, &tools, &settings));
        // You may have changed or removed it while the site answered.
        let Some(saved) = self.follows().into_iter().find(|one| one.id == follow.id) else { return };
        (follow.choice, follow.rules, follow.keep, follow.paused, follow.quiet) = (saved.choice, saved.rules, saved.keep, saved.paused, saved.quiet);
        follow.checked = files::now();
        match found {
            Ok(Found::List(probe, list)) => {
                follow.trouble = None;
                follow.thumbnail = follow.thumbnail.or(probe.thumbnail.clone());
                self.take_new(&mut follow, &probe, list);
            }
            // yt-dlp reads a channel with one video as that video.
            Ok(Found::Video(probe)) => {
                follow.trouble = None;
                let list = List { kind: follow.kind, url: follow.url.clone(), title: follow.title.clone(), entries: vec![Entry::of(&probe)], more: false };
                self.take_new(&mut follow, &probe, list);
            }
            // The first video that it publishes will be new.
            Err(trouble) if trouble.detail == probe::EMPTY => (follow.trouble, follow.begun) = (None, true),
            Ok(Found::Elsewhere(there)) => follow.trouble = Some(Trouble::new(TroubleKind::Unsupported, there)),
            Err(trouble) => follow.trouble = Some(trouble),
        }
        let _ = self.store.save_follow(&follow);
        self.tidy(&follow);
        self.tell_follows();
    }

    fn take_new(&self, follow: &mut Follow, probe: &Probe, list: List) {
        let known = self.store.seen(&follow.id).unwrap_or_default();
        let count = list.entries.len() as u32;
        let mut fresh: Vec<(u32, Entry)> = list.entries.into_iter().enumerate().map(|(at, entry)| (at as u32 + 1, entry)).filter(|(_, entry)| !known.contains(&entry.key())).collect();
        // Members see some videos days before the rest, so a closed one can open later.
        fresh.retain(|(_, entry)| !(entry.closed && (follow.rules.no_members || !follow.begun)));
        if !follow.begun {
            // The first check only takes note of the videos. You choose which of those to download in the list.
            follow.begun = true;
            return self.store.see(&follow.id, fresh.iter().map(|(_, entry)| entry.key())).unwrap_or_default();
        }
        if follow.kind == ListKind::Channel {
            // The oldest first, to download them in the order they came out.
            fresh.reverse();
        }
        let today = files::day_of(files::now());
        if follow.counted != today {
            (follow.counted, follow.today) = (today, 0);
        }
        let mut jobs = vec![];
        for (place, entry) in fresh {
            if !follow.rules.allow_entry(&entry) {
                let _ = self.store.see(&follow.id, [entry.key()]);
                continue;
            }
            if follow.rules.per_day.is_some_and(|most| follow.today >= most) {
                break;
            }
            follow.today += 1;
            let _ = self.store.see(&follow.id, [entry.key()]);
            let in_list = (follow.kind != ListKind::Channel).then(|| InList { title: follow.title.clone(), place, count });
            jobs.push(Job { list: in_list, follow: Some(follow.id.clone()), ..Job::new(entry.probe(&probe.site), follow.choice.clone()) });
        }
        if !jobs.is_empty() {
            self.change(|now| now.jobs.extend(jobs));
        }
    }

    /// Moves to the Trash the files that a channel no longer keeps.
    pub(crate) fn tidy(&self, follow: &Follow) {
        if follow.keep == Keep::default() {
            return;
        }
        let library = self.library();
        let mut items: Vec<&Item> = library.iter().filter(|item| item.follow.as_ref() == Some(&follow.id) && !item.missing).collect();
        items.sort_by(|a, b| (&b.published, b.finished).cmp(&(&a.published, a.finished)));
        for id in too_many(follow.keep, &items, files::now()) {
            if let Err(error) = self.trash(&id) {
                self.log(&format!("tidy {id}: {error}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_skip_what_you_said() {
        let entry = |title: &str, kind| Entry { url: "https://a.com/1".into(), item: None, id: "1".into(), title: title.into(), author: None, duration: Some(600.0), thumbnail: None, published: Some("2026-05-01".into()), kind, closed: false, had: false };
        let rules = Rules { with: "review, test".into(), without: "teaser".into(), from: Some("2026-01-01".into()), longest: Some(3600.0), ..Default::default() };
        assert!(rules.allow_entry(&entry("Camera Review", EntryKind::Video)));
        assert!(!rules.allow_entry(&entry("Camera Review", EntryKind::Short)));
        assert!(!rules.allow_entry(&entry("Review teaser", EntryKind::Video)));
        assert!(!rules.allow_entry(&entry("Vlog", EntryKind::Video)));
        assert!(!rules.allow("A review", Some(7200.0), None) && !rules.allow("A review", None, Some("2025-12-31")));
        // Without a date in the list, the app checks it when it reads the video.
        assert!(rules.allow("A review", None, None));
    }

    #[test]
    fn keeps_the_newest_and_the_ones_you_protect() {
        let item = |id: &str, days: f64, protected| {
            let json = serde_json::json!({ "id": id, "url": "", "site": "", "title": "", "author": null, "duration": null, "thumbnail": null, "kind": "video", "quality": "", "path": "", "files": [], "bytes": 0, "finished": (100.0 - days) as u64 * 86_400, "protected": protected });
            serde_json::from_value::<Item>(json).unwrap()
        };
        let items = [item("a", 1.0, false), item("b", 2.0, true), item("c", 3.0, false), item("d", 40.0, false)];
        let items: Vec<&Item> = items.iter().collect();
        let now = 100.0 * 86_400.0;
        assert_eq!(too_many(Keep { count: Some(1), days: None }, &items, now), ["c", "d"]);
        assert_eq!(too_many(Keep { count: None, days: Some(30) }, &items, now), ["d"]);
        assert!(too_many(Keep::default(), &items, now).is_empty());
    }
}
