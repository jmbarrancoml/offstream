//! The queue: what goes next, what is running, and what to do when one fails.

use crate::args::{Tools, Way};
use crate::probe::Found;
use crate::runner::{self, Links, Progress};
use crate::store::ME;
use crate::system::{self, Awake};
use crate::types::*;
use crate::{Core, Now, choice, engine, errors, files, notices};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Pause,
    Remove,
    Quit,
}

/// A download that has a thread, and the process group that works for it.
#[derive(Default)]
pub struct Running {
    group: Option<i32>,
    stop: Option<Stop>,
}

impl Running {
    pub fn stop(&mut self, why: Stop) {
        self.stop = Some(why);
        if let Some(group) = self.group {
            runner::stop(group);
        }
    }
}

/// Progress reaches the window four times a second.
const TICK: Duration = Duration::from_millis(250);

impl Core {
    pub fn jobs(&self) -> Vec<Job> {
        self.now().jobs.iter().map(for_window).collect()
    }

    pub fn start(&self, probe: Probe, choice: Choice, origin: Origin) {
        self.add(vec![from(probe, choice, origin)]);
    }

    /// Starts the videos that you chose in a list. Nobody has read them yet, so each one is read when its turn comes.
    pub fn start_list(&self, title: &str, site: &str, count: u32, picked: Vec<Picked>, choice: &Choice, origin: &Origin) -> Result<(), String> {
        let job = |one: Picked| {
            let list = (!title.is_empty()).then(|| InList { title: title.into(), place: one.place, count });
            Ok(from(one.entry.probe(site), choice::patched(choice, &one.own)?, Origin { list, ..origin.clone() }))
        };
        self.add(picked.into_iter().map(job).collect::<Result<Vec<_>, String>>()?);
        Ok(())
    }

    fn add(&self, jobs: Vec<Job>) {
        self.change(|now| now.jobs.extend(jobs));
    }

    /// What to do when the queue ends. It counts once.
    pub fn sleep_at_the_end(&self, on: bool) {
        self.now().sleep_at_the_end = on;
    }

    pub fn pause(&self, id: &str) {
        self.change(|now| pause(now, |job| job.id == id));
    }

    pub fn pause_all(&self) {
        self.change(|now| pause(now, |_| true));
    }

    /// Goes on with a paused one, or starts now one that waits for its hour.
    pub fn resume(&self, id: &str) {
        self.change(|now| {
            again(now, |job| job.id == id && matches!(job.state, State::Paused | State::Waiting));
            if let Some(job) = now.jobs.iter_mut().find(|job| job.id == id && job.state == State::Waiting) {
                // A moment that you chose counts more than the hours of the settings.
                job.start_at = Some(0.0);
            }
        });
    }

    /// Leaves a download for another moment, in seconds since 1970.
    pub fn schedule(&self, id: &str, at: f64) {
        self.change(|now| {
            pause(now, |job| job.id == id);
            again(now, |job| job.id == id && job.state == State::Paused);
            if let Some(job) = now.jobs.iter_mut().find(|job| job.id == id) {
                job.start_at = Some(at);
            }
        });
    }

    pub fn resume_all(&self) {
        self.change(|now| again(now, |job| job.state == State::Paused));
    }

    pub fn retry_failed(&self) {
        self.change(|now| again(now, |job| job.state == State::Failed));
    }

    /// Tries again with some fields of the choice changed, as JSON: `{ "folder": "…" }`.
    pub fn retry(&self, id: &str, patch: Option<serde_json::Value>) -> Result<(), String> {
        let mut now = self.now();
        let Some(job) = now.jobs.iter_mut().find(|job| job.id == id) else { return Ok(()) };
        if let Some(serde_json::Value::Object(patch)) = patch {
            job.choice = choice::patched(&job.choice, &patch)?;
            job.total = choice::plan(&job.probe, &job.choice).bytes;
        }
        now.tries.remove(id);
        drop(now);
        self.change(|now| again(now, |job| job.id == id && job.state == State::Failed));
        Ok(())
    }

    /// Takes a download off the queue. What it had downloaded by halves goes too, and finished files stay.
    pub fn remove(&self, id: &str) {
        self.change(|now| {
            if let Some(running) = now.running.get_mut(id) {
                running.stop(Stop::Remove);
            }
            now.jobs.retain(|job| job.id != id);
            now.tries.remove(id);
        });
        if !self.now().running.contains_key(id) {
            let _ = fs::remove_dir_all(self.work(id));
        }
    }

    /// Puts a waiting download before another one. `before` can also be "first" or "last".
    pub fn move_job(&self, id: &str, before: &str) {
        self.change(|now| {
            let Some(at) = now.jobs.iter().position(|job| job.id == id) else { return };
            let job = now.jobs.remove(at);
            let to = match before {
                "last" => None,
                "first" => now.jobs.iter().position(|job| job.state == State::Waiting),
                other => now.jobs.iter().position(|job| job.id == other),
            };
            now.jobs.insert(to.unwrap_or(now.jobs.len()), job);
        });
    }

    pub fn clear_done(&self) {
        self.change(|now| now.jobs.retain(|job| job.state != State::Done));
    }

    pub fn is_busy(&self) -> bool {
        !self.now().running.is_empty()
    }

    fn work(&self, id: &str) -> PathBuf {
        self.folder.join("work").join(id)
    }

    /// Changes the queue, saves it and shows it.
    pub(crate) fn change(&self, change: impl FnOnce(&mut Now)) {
        let jobs = {
            let mut now = self.now();
            change(&mut now);
            now.unseen = false;
            let _ = self.store.save_jobs(&now.jobs);
            now.jobs.iter().map(for_window).collect()
        };
        self.wake.notify_all();
        self.voice.jobs(jobs);
    }

    pub(crate) fn keep_queue(self: Arc<Self>) {
        std::thread::spawn(move || {
            let mut awake = None;
            loop {
                let (next, seen) = {
                    let now = self.now();
                    let mut now = self.wake.wait_timeout(now, TICK).unwrap_or_else(|broken| broken.into_inner()).0;
                    if now.closing {
                        return;
                    }
                    let next = take_next(&mut now, files::now(), system::hour());
                    let busy = !now.running.is_empty() && now.settings.awake;
                    if busy != awake.is_some() {
                        awake = busy.then(Awake::start);
                    }
                    let seen = std::mem::take(&mut now.unseen).then(|| now.jobs.iter().map(for_window).collect::<Vec<_>>());
                    (next, seen)
                };
                match (next, seen) {
                    (Some(job), _) => {
                        self.change(|_| {});
                        let core = self.clone();
                        std::thread::spawn(move || core.run(job));
                    }
                    (None, Some(jobs)) => self.voice.jobs(jobs),
                    _ => {}
                }
            }
        });
    }

    /// Reads one that came from a list, and puts what it finds in the queue. None when the rules of its channel leave it out.
    fn know(&self, job: Job, tools: &Tools, settings: &Settings) -> Result<Option<Job>, Trouble> {
        let mut found = self.find(&job.probe.url, job.probe.item, Some(1), tools, settings)?;
        if let Found::List(_, List { entries, .. }) = &found {
            // A search for a song: the first answer is the one.
            found = self.find(&entries[0].url, entries[0].item, Some(1), tools, settings)?;
        }
        let Found::Video(probe) = found else { return Err(Trouble::new(TroubleKind::Unsupported, "This link is a list inside another list")) };
        if let Some(follow) = job.follow.as_ref().and_then(|id| self.follows().into_iter().find(|one| one.id == *id))
            && !follow.rules.allow(&probe.title, probe.duration, probe.published.as_deref())
        {
            return Ok(None);
        }
        let mut choice = job.choice.clone();
        if choice.take == Take::Video && probe.pictures.is_empty() {
            choice.take = Take::Sound;
        }
        let total = choice::plan(&probe, &choice).bytes;
        let job = Job { probe, choice, ..job };
        self.change(|now| {
            if let Some(one) = now.jobs.iter_mut().find(|one| one.id == job.id) {
                (one.probe, one.choice, one.total, one.step) = (job.probe.clone(), job.choice.clone(), total, Step::Starting);
            }
        });
        Ok(Some(job))
    }

    fn run(self: Arc<Self>, mut job: Job) {
        let id = job.id.clone();
        let outcome = self.wait_for_tools().and_then(|(tools, settings)| {
            if job.probe.is_light() && job.probe.live != Live::Upcoming {
                self.progress(&id, Progress { step: Some(Step::Reading), ..Default::default() });
                match self.know(job.clone(), &tools, &settings)? {
                    Some(known) => job = known,
                    None => return Ok(vec![]),
                }
            }
            // The limit is for the whole app, so the ones that run share it.
            let sharing = self.now().running.len().max(1) as u64;
            let links = Links {
                progress: &|progress| self.progress(&id, progress),
                started: &|group| {
                    let mut now = self.now();
                    let running = now.running.entry(id.clone()).or_default();
                    running.group = Some(group);
                    running.stop.is_none()
                },
                log: &|text| {
                    if !job.choice.private {
                        self.log(text);
                    }
                },
            };
            let way = |blocked| Way { page: job.probe.from.clone(), ..self.way(&job.probe.url, blocked, &settings) };
            let download = |blocked| runner::download(&job, &tools, &settings, &way(blocked), &self.work(&id), settings.limit.map(|limit| limit / sharing), &links);
            match download(false) {
                Err(trouble) if trouble.kind == TroubleKind::Region && settings.proxy.is_some() => download(true),
                done => done,
            }
        });
        if outcome.as_ref().is_ok_and(Vec::is_empty) {
            self.now().running.remove(&id);
            return self.remove(&id);
        }
        self.settle(job, outcome);
        self.rest();
    }

    /// Puts the computer to sleep if that was the last one and you asked for it.
    fn rest(&self) {
        let mut now = self.now();
        let more = now.jobs.iter().any(|job| matches!(job.state, State::Waiting | State::Running) || job.retry_at.is_some());
        if now.sleep_at_the_end && !more {
            now.sleep_at_the_end = false;
            drop(now);
            system::sleep();
        }
    }

    fn progress(&self, id: &str, progress: Progress) {
        let mut now = self.now();
        let Some(job) = now.jobs.iter_mut().find(|job| job.id == id) else { return };
        job.step = progress.step.unwrap_or(job.step);
        job.bytes = progress.bytes.unwrap_or(job.bytes);
        job.total = progress.total.or(job.total);
        (job.speed, job.left, job.part) = (progress.speed, progress.left, progress.part);
        now.unseen = true;
    }

    /// Writes down how a download ended.
    fn settle(&self, job: Job, outcome: Result<Vec<PathBuf>, Trouble>) {
        let id = &job.id;
        let stopped = self.now().running.remove(id).and_then(|running| running.stop);
        match (outcome, stopped) {
            (Ok(done), _) => self.finish(job, done),
            (Err(_), Some(Stop::Remove)) => {
                let _ = fs::remove_dir_all(self.work(id));
            }
            // The queue already says what happens with these.
            (Err(_), Some(Stop::Pause | Stop::Quit)) => {}
            (Err(trouble), None) => {
                self.log(&format!("{id} failed: {:?}", trouble.kind));
                let tries = *self.now().tries.get(id).unwrap_or(&0);
                let wait = errors::wait_before(trouble.kind, tries);
                if trouble.kind == TroubleKind::Blocked && tries == 0 {
                    // Sites change and yt-dlp catches up in hours, so a new version is the first thing to try.
                    let _ = self.update_engine();
                }
                let mut lost = None;
                self.change(|now| {
                    now.tries.insert(id.clone(), tries + 1);
                    let Some(job) = now.jobs.iter_mut().find(|job| job.id == *id) else { return };
                    (job.state, job.speed, job.left, job.part) = (State::Failed, None, None, None);
                    (job.trouble, job.retry_at) = (Some(trouble), wait.map(|wait| files::now() + wait));
                    lost = Some(for_window(job)).filter(|job| job.retry_at.is_none());
                });
                if let Some(job) = lost {
                    self.tell_outside(&job, &format!("Couldn't download {}", job.probe.title));
                }
            }
        }
    }

    fn finish(&self, job: Job, done: Vec<PathBuf>) {
        let _ = fs::remove_dir_all(self.work(&job.id));
        let bytes = done.iter().filter_map(|path| Some(fs::metadata(path).ok()?.len())).sum();
        let paths: Vec<String> = done.iter().map(|path| path.to_string_lossy().into_owned()).collect();
        let private = job.choice.private;
        let cover = job.probe.thumbnail.as_ref().filter(|_| !private).and_then(|url| engine::fetch_cover(url, &self.folder.join("covers").join(&job.id)));
        let item = Item {
            id: job.id.clone(),
            url: job.probe.url.clone(),
            site: job.probe.site.clone(),
            // The name of the first photo has its number.
            title: if job.probe.photos.is_some() { files::name_for(&job, "") } else { done[0].file_stem().unwrap_or_default().to_string_lossy().into_owned() },
            author: job.probe.author.clone(),
            duration: if job.choice.clips.is_empty() { job.probe.duration } else { Some(job.choice.clips.iter().map(|clip| clip.to - clip.from).sum()) },
            thumbnail: cover.map(|path| path.to_string_lossy().into_owned()),
            kind: match job.choice.take {
                _ if job.probe.photos.is_some() => Kind::Other,
                Take::Sound => Kind::Sound,
                Take::Extras => Kind::Other,
                Take::Video | Take::Both => Kind::Video,
            },
            quality: quality(&job, &done[0]),
            path: paths[0].clone(),
            files: paths.clone(),
            bytes,
            finished: files::now() as u64,
            missing: false,
            key: job.probe.key(),
            follow: job.follow.clone(),
            published: job.probe.published.clone(),
            protected: false,
            gone: false,
        };
        if !private {
            let _ = self.store.save_item(&item);
            let _ = self.store.see(ME, [item.key]);
        }
        let mut finished = None;
        self.change(|now| {
            now.tries.remove(&job.id);
            // Someone may have taken it off the list while its last file was moving.
            let Some(job) = now.jobs.iter_mut().find(|one| one.id == job.id) else { return };
            (job.state, job.speed, job.left, job.part, job.trouble) = (State::Done, None, None, None, None);
            (job.bytes, job.total, job.files) = (bytes, Some(bytes), paths);
            finished = Some(for_window(job));
        });
        self.tell_library();
        let Some(job) = finished else { return };
        let follow = job.follow.as_ref().and_then(|id| self.follows().into_iter().find(|one| one.id == *id));
        if let Some(script) = &job.choice.script
            && let Err(error) = system::run_script(script, &job.files, &job.probe.url)
        {
            self.log(&error);
        }
        if job.choice.after != After::Nothing {
            system::show(&job.files[0], job.choice.after == After::Reveal);
        }
        if follow.as_ref().is_none_or(|follow| !follow.quiet) {
            self.tell_outside(&job, &format!("Downloaded {}", job.probe.title));
            if self.settings().notify {
                self.voice.finished(job);
            }
        }
        if let Some(follow) = follow {
            self.tidy(&follow);
        }
    }

    /// Tells Telegram and the others, without making the queue wait for them.
    fn tell_outside(&self, job: &Job, text: &str) {
        let now = self.now();
        let to: Vec<Notice> = now.settings.notices.iter().filter(|notice| !notices::waits(notice, job, &now.jobs)).cloned().collect();
        drop(now);
        if to.is_empty() || job.choice.private {
            return;
        }
        let (job, text) = (job.clone(), text.to_string());
        let list = job.list.as_ref().map(|list| format!("Finished the list {}", list.title));
        std::thread::spawn(move || {
            for notice in to {
                let _ = notices::send(&notice, list.as_deref().filter(|_| notice.grouped).unwrap_or(&text), Some(&job));
            }
        });
    }
}

/// Builds a job out of what the window sends.
fn from(probe: Probe, choice: Choice, origin: Origin) -> Job {
    let state = if origin.paused { State::Paused } else { State::Waiting };
    Job { state, list: origin.list, start_at: origin.start_at, follow: origin.follow, ..Job::new(probe, choice) }
}

/// Like "1080p60", or "MP3" when it is only sound.
fn quality(job: &Job, file: &std::path::Path) -> String {
    let name = choice::plan(&job.probe, &job.choice).picture.as_ref().map(choice::quality_name).unwrap_or_default();
    if name.is_empty() { file.extension().unwrap_or_default().to_string_lossy().to_uppercase() } else { name }
}

/// The window doesn't need every format of every video four times a second.
fn for_window(job: &Job) -> Job {
    let probe = &job.probe;
    Job {
        id: job.id.clone(),
        probe: Probe {
            item: probe.item,
            id: probe.id.clone(),
            site: probe.site.clone(),
            author: probe.author.clone(),
            home: probe.home.clone(),
            duration: probe.duration,
            thumbnail: probe.thumbnail.clone(),
            published: probe.published.clone(),
            live: probe.live,
            strip: probe.strip.clone(),
            photos: probe.photos,
            from: probe.from.clone(),
            ..Probe::light(&probe.url, &probe.title)
        },
        choice: job.choice.clone(),
        trouble: job.trouble.clone(),
        files: job.files.clone(),
        list: job.list.clone(),
        follow: job.follow.clone(),
        ..*job
    }
}

fn pause(now: &mut Now, which: impl Fn(&Job) -> bool) {
    for job in now.jobs.iter_mut().filter(|job| matches!(job.state, State::Running | State::Waiting) && which(job)) {
        if let Some(running) = now.running.get_mut(&job.id) {
            running.stop(Stop::Pause);
        }
        (job.state, job.speed, job.left) = (State::Paused, None, None);
    }
}

fn again(now: &mut Now, which: impl Fn(&Job) -> bool) {
    for job in now.jobs.iter_mut().filter(|job| which(job)) {
        (job.state, job.trouble, job.retry_at) = (State::Waiting, None, None);
    }
}

/// Picks the next download if there is room for one.
fn take_next(now: &mut Now, time: f64, hour: u8) -> Option<Job> {
    for job in &mut now.jobs {
        if job.state == State::Failed && job.retry_at.is_some_and(|at| at <= time) {
            (job.state, job.retry_at, job.trouble) = (State::Waiting, None, None);
        }
    }
    if now.running.len() >= now.settings.parallel.max(1) || time - now.last_start < now.settings.pause as f64 {
        return None;
    }
    // One that you paused and resumed at once may still be closing its files.
    let open = system::is_open(now.settings.hours, hour);
    let its_time = |job: &Job| job.start_at.map_or(open, |at| at <= time);
    let job = now.jobs.iter_mut().find(|job| job.state == State::Waiting && its_time(job) && !now.running.contains_key(&job.id))?;
    (job.state, job.step) = (State::Running, Step::Starting);
    now.running.insert(job.id.clone(), Running::default());
    now.last_start = time;
    Some(job.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(settings: Settings, states: &[State]) -> Now {
        let json = r#"{"title":"a","formats":[{"format_id":"0","ext":"mp4","vcodec":"avc1","acodec":"mp4a","height":720}]}"#;
        let probe = crate::probe::parse(json, "https://fake.test/a").unwrap();
        let choice = choice::first(&probe, &settings);
        let job = |(at, state): (usize, &State)| Job { id: at.to_string(), state: *state, ..Job::new(probe.clone(), choice.clone()) };
        Now { jobs: states.iter().enumerate().map(job).collect(), ..Now::new(vec![], settings) }
    }

    #[test]
    fn the_window_gets_all_but_the_formats() {
        let json = include_str!("../tests/data/sintel.json");
        let probe = Probe { item: Some(2), photos: Some(3), live: Live::Now, from: Some("https://page.test".into()), ..crate::probe::parse(json, "https://fake.test/a").unwrap() };
        assert!(probe.author.is_some() && probe.home.is_some() && probe.thumbnail.is_some() && probe.published.is_some() && probe.strip.is_some());
        let job = Job { follow: Some("a".into()), files: vec!["b".into()], ..Job::new(probe.clone(), choice::first(&probe, &Settings::default())) };
        let light = Probe { pictures: vec![], sounds: vec![], subtitles: vec![], chapters: vec![], ..probe.clone() };
        assert_eq!(for_window(&job), Job { probe: light.clone(), ..job.clone() });
        // One from a list knows what the list says, until its turn comes.
        assert_eq!(Entry::of(&probe).probe(&probe.site), Probe { home: None, strip: None, photos: None, live: Live::No, from: None, ..light });
    }

    #[test]
    fn a_download_that_an_older_app_saved_keeps_its_speed() {
        let job = &now(Settings::default(), &[State::Waiting]).jobs[0];
        let mut old = serde_json::to_value(job).unwrap();
        assert!(old["choice"].as_object_mut().unwrap().remove("tempo").is_some());
        assert_eq!(serde_json::from_value::<Job>(old).unwrap(), *job);
    }

    #[test]
    fn each_one_waits_for_its_hour() {
        let mut now = now(Settings { hours: Some((1, 7)), ..Default::default() }, &[State::Waiting, State::Waiting]);
        now.jobs[1].start_at = Some(500.0);
        assert!(take_next(&mut now, 499.0, 12).is_none());
        // The moment that you chose for one counts more than the hours for all.
        assert_eq!(take_next(&mut now, 500.0, 12).unwrap().id, "1");
        assert_eq!(take_next(&mut now, 500.0, 1).unwrap().id, "0");
    }

    #[test]
    fn a_failed_one_comes_back_when_its_time_comes() {
        let mut now = now(Settings::default(), &[State::Failed]);
        now.jobs[0].retry_at = Some(100.0);
        assert!(take_next(&mut now, 99.0, 0).is_none());
        assert_eq!(take_next(&mut now, 100.0, 0).unwrap().id, "0");
        assert_eq!((now.jobs[0].state, now.jobs[0].retry_at), (State::Running, None));
    }

    #[test]
    fn leaves_the_wait_you_asked_for_between_two() {
        let mut now = now(Settings { pause: 30, ..Default::default() }, &[State::Waiting, State::Waiting]);
        assert_eq!(take_next(&mut now, 1000.0, 0).unwrap().id, "0");
        assert!(take_next(&mut now, 1029.0, 0).is_none());
        assert_eq!(take_next(&mut now, 1030.0, 0).unwrap().id, "1");
    }
}
