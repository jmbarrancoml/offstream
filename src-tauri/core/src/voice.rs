//! Reports what changes. The window gets each change right away, and phones and browsers get them when they ask.

use crate::types::*;
use crate::{Core, Listener, files};
use serde_json::{Value, json};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// How long a request from a phone or browser waits for a change.
const PATIENCE: Duration = Duration::from_secs(25);

#[derive(Clone, Copy)]
enum Topic {
    Jobs,
    Library,
    Settings,
    Engine,
    Follows,
}

pub struct Voice {
    listener: Box<dyn Listener>,
    /// The moment of the last change of each topic.
    marks: Mutex<[u64; 5]>,
    news: Condvar,
}

impl Voice {
    pub fn new(listener: impl Listener) -> Self {
        // The count starts from the clock, so it's also higher each time the app opens.
        let start = (files::now() * 1000.0) as u64;
        Self { listener: Box::new(listener), marks: Mutex::new([start; 5]), news: Condvar::new() }
    }

    fn marks(&self) -> MutexGuard<'_, [u64; 5]> {
        self.marks.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn mark(&self, topic: Topic) {
        let mut marks = self.marks();
        marks[topic as usize] = marks.iter().max().map_or(1, |last| last + 1);
        self.news.notify_all();
    }

    pub fn jobs(&self, jobs: Vec<Job>) {
        self.mark(Topic::Jobs);
        self.listener.jobs(jobs);
    }

    pub fn library(&self, items: Vec<Item>) {
        self.mark(Topic::Library);
        self.listener.library(items);
    }

    pub fn settings(&self, settings: Settings) {
        self.mark(Topic::Settings);
        self.listener.settings(settings);
    }

    pub fn engine(&self, engine: Engine) {
        self.mark(Topic::Engine);
        self.listener.engine(engine);
    }

    pub fn follows(&self, follows: Vec<Follow>) {
        self.mark(Topic::Follows);
        self.listener.follows(follows);
    }

    pub fn finished(&self, job: Job) {
        self.listener.finished(job);
    }

    /// Waits until something is newer than `since`, or until time runs out, and returns the marks.
    fn wait(&self, since: u64, patience: Duration) -> [u64; 5] {
        let marks = self.marks();
        *self.news.wait_timeout_while(marks, patience, |marks| marks.iter().all(|mark| *mark <= since)).unwrap_or_else(|broken| broken.into_inner()).0
    }
}

impl Core {
    /// What changed after `since`, the `at` of the previous answer. Zero returns everything.
    pub fn changes(&self, since: u64) -> Value {
        self.changes_within(since, PATIENCE)
    }

    fn changes_within(&self, since: u64, patience: Duration) -> Value {
        let marks = self.voice.wait(since, patience);
        let mut news = json!({ "at": marks.iter().max() });
        let mut say = |topic: Topic, name: &str, value: &dyn Fn() -> Value| {
            if marks[topic as usize] > since {
                news[name] = value();
            }
        };
        say(Topic::Jobs, "jobs", &|| json!(self.jobs()));
        say(Topic::Library, "library", &|| json!(self.library()));
        say(Topic::Settings, "settings", &|| json!(self.settings()));
        say(Topic::Engine, "engine", &|| json!(self.engine()));
        say(Topic::Follows, "follows", &|| json!(self.follows()));
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Nobody;

    #[test]
    fn says_only_what_is_new() {
        let voice = Voice::new(Nobody);
        let first = voice.wait(0, Duration::from_secs(5));
        let at = *first.iter().max().unwrap();
        voice.library(vec![]);
        let then = voice.wait(at, Duration::from_secs(5));
        assert!(then[Topic::Library as usize] > at && then[Topic::Jobs as usize] <= at);
        // Without changes, it answers when the wait ends.
        let last = *then.iter().max().unwrap();
        assert_eq!(voice.wait(last, Duration::from_millis(10)), then);
    }
}
