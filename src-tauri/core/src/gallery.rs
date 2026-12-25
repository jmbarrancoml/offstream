//! Pages with photos. yt-dlp only takes videos, so gallery-dl does these.

use crate::args::{self, Way};
use crate::runner::{self, Links, Progress};
use crate::types::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The most photos to take from one page.
pub const MOST: u32 = 500;

/// What a page has, or None when gallery-dl finds no photos in it either.
pub fn look_at(program: &Path, url: &str, settings: &Settings, way: &Way) -> Option<Probe> {
    let output = Command::new(program).args(args::to_gallery(url, settings, way, &["-j"])).output().ok()?;
    read(&String::from_utf8_lossy(&output.stdout), url)
}

/// Reads the output of `gallery-dl -j`, a list of messages. The ones that start with 3 are files.
fn read(json: &str, url: &str) -> Option<Probe> {
    let messages: Vec<Value> = serde_json::from_str(json).ok()?;
    let files: Vec<&Value> = messages.iter().filter(|one| one[0] == 3).collect();
    let about = &files.first()?[2];
    // Each site has its own names for these.
    let text = |names: &[&str]| names.iter().find_map(|name| about.pointer(name)?.as_str()).map(str::trim).filter(|text| !text.is_empty()).map(String::from);
    let author = text(&["/author/name", "/user/name", "/username", "/author", "/user", "/uploader"]);
    let site = Probe::light(url, "").site;
    let title = text(&["/title", "/description", "/content", "/caption"]).and_then(|title| Some(title.lines().next()?.chars().take(120).collect()));
    Some(Probe {
        id: ["/post_id", "/tweet_id", "/post_shortcode", "/id"].iter().find_map(|name| about.pointer(name)).map(|id| id.as_str().map_or_else(|| id.to_string(), String::from)).unwrap_or_default(),
        title: title.or_else(|| author.clone()).unwrap_or(site),
        author,
        thumbnail: files[0][1].as_str().filter(|one| crate::links::is_web(one)).map(String::from),
        published: text(&["/date", "/post_date"]).and_then(|date| date.get(..10).map(String::from)),
        photos: Some(files.len() as u32),
        ..Probe::light(url, "")
    })
}

/// Downloads the photos to `work` and returns them in order.
pub fn download(program: &Path, job: &Job, settings: &Settings, way: &Way, work: &Path, links: &Links) -> Result<Vec<PathBuf>, Trouble> {
    let total = job.probe.photos.unwrap_or(1).max(1);
    let mut done: Vec<PathBuf> = vec![];
    let mut command = Command::new(program);
    command.args(args::to_gallery(&job.probe.url, settings, way, &["-D", &work.to_string_lossy()]));
    (links.progress)(Progress { step: Some(Step::Picture), part: Some(0.0), ..Default::default() });
    runner::run(command, None, settings.low_priority, links, |line| {
        // It prints the path of each file, with a "#" before the ones that were already there.
        let path = PathBuf::from(line.strip_prefix("# ").unwrap_or(line));
        if path.starts_with(work) && !done.contains(&path) {
            done.push(path);
            (links.progress)(Progress { part: Some((done.len() as f64 / total as f64).min(1.0)), ..Default::default() });
        }
    })?;
    done.retain(|path| path.is_file());
    if done.is_empty() { Err(Trouble::new(TroubleKind::Gone, "gallery-dl finished but didn't save any file")) } else { Ok(done) }
}

/// The end of the name of each photo: " 01.jpg", or ".jpg" when there is only one.
pub fn endings(files: Vec<PathBuf>) -> Vec<(PathBuf, String)> {
    let wide = files.len().to_string().len().max(2);
    let alone = files.len() == 1;
    let ending = |(place, path): (usize, PathBuf)| {
        let ext = path.extension().unwrap_or_default().to_string_lossy().into_owned();
        (path, if alone { format!(".{ext}") } else { format!(" {place:0wide$}.{ext}") })
    };
    (1..).zip(files).map(ending).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_photos_of_a_page() {
        let json = r#"[[2,{"id":7}],[3,"https://a.test/1.jpg",{"id":7,"content":"The harbour\nat night","author":{"name":"ana"},"date":"2026-03-04 10:00:00"}],[3,"https://a.test/2.jpg",{"id":7}]]"#;
        let probe = read(json, "https://a.test/p/7").unwrap();
        assert_eq!((probe.photos, probe.title.as_str(), probe.id.as_str()), (Some(2), "The harbour", "7"));
        assert_eq!((probe.author.as_deref(), probe.published.as_deref(), probe.is_light()), (Some("ana"), Some("2026-03-04"), false));
        assert_eq!(probe.thumbnail.as_deref(), Some("https://a.test/1.jpg"));
        // It says its errors in the same list.
        assert!(read(r#"[[-1,{"error":"NotFoundError","message":"no"}]]"#, "https://a.test").is_none());
    }

    /// A gallery-dl that does what `script` says, in a folder of its own.
    fn fake(script: &str) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let work = std::env::temp_dir().join(format!("ytdlp-gallery-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&work).unwrap();
        let program = work.join("gallery-dl");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        (program, work)
    }

    #[test]
    fn looks_at_a_page_and_downloads_its_photos() {
        let script = r##"for last; do :; done; [ "$last" = "https://a.test/p/7" ] || exit 1
            case "$*" in
                *" -j "*) echo '[[3,"https://a.test/1.jpg",{"id":7,"title":"The harbour"}],[3,"https://a.test/2.jpg",{"id":7}]]';;
                *) while [ "$1" != "-D" ]; do shift; done
                   echo 1 > "$2/b.jpg"; echo 2 > "$2/a.png"
                   echo "$2/b.jpg"; echo "# $2/a.png"; echo "$2/lost.jpg"; echo "a word about /something/else";;
            esac"##;
        let (program, work) = fake(script);
        let (settings, way) = (Settings { browser: Browser::None, ..Default::default() }, Way::default());
        let probe = look_at(&program, "https://a.test/p/7", &settings, &way).unwrap();
        assert_eq!((probe.photos, probe.title.as_str()), (Some(2), "The harbour"));
        let choice = crate::choice::first(&probe, &settings);
        let parts = std::sync::Mutex::new(vec![]);
        let links = Links { progress: &|now| parts.lock().unwrap().extend(now.part), started: &|_| true, log: &|_| {} };
        let files = download(&program, &Job::new(probe, choice), &settings, &way, &work, &links).unwrap();
        assert_eq!(files, [work.join("b.jpg"), work.join("a.png")]);
        assert_eq!(parts.lock().unwrap()[..3], [0.0, 0.5, 1.0]);
        std::fs::remove_dir_all(work).unwrap();
    }

    #[test]
    fn says_when_no_photo_arrives() {
        let (program, work) = fake("exit 0");
        let settings = Settings::default();
        let probe = Probe { photos: Some(1), ..Probe::light("https://a.test/p/7", "a") };
        let job = Job::new(probe.clone(), crate::choice::first(&probe, &settings));
        let links = Links { progress: &|_| {}, started: &|_| true, log: &|_| {} };
        assert_eq!(download(&program, &job, &settings, &Way::default(), &work, &links).unwrap_err().kind, TroubleKind::Gone);
        assert!(look_at(&program, "https://a.test/p/7", &settings, &Way::default()).is_none());
        std::fs::remove_dir_all(work).unwrap();
    }

    #[test]
    fn photos_keep_their_order_in_their_names() {
        let names = |files: &[&str]| endings(files.iter().map(PathBuf::from).collect()).into_iter().map(|(_, ending)| ending).collect::<Vec<_>>();
        assert_eq!(names(&["/w/b.jpg", "/w/a.png"]), [" 01.jpg", " 02.png"]);
        assert_eq!(names(&["/w/b.jpg"]), [".jpg"]);
    }
}
