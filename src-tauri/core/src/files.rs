//! Names, folders and the disk.

use crate::types::*;
use chrono::{DateTime, NaiveDate};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A disk allows 255 bytes. The rest is for the clip number, the language and the extension.
const LONGEST: usize = 200;

/// The user's home folder.
pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

/// Adds a line at the end of a file. It writes the line and its end together, because `writeln!` writes them apart and two
/// downloads could mix their lines.
pub fn add_line(path: &Path, line: &str) -> io::Result<()> {
    fs::File::options().create(true).append(true).open(path)?.write_all(format!("{line}\n").as_bytes())
}

/// A name that works on a Mac and also on a USB stick for Windows.
pub fn clean(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(char) = chars.next() {
        match char {
            // "Sintel: the film" reads better as "Sintel - the film".
            ':' if chars.peek() == Some(&' ') => out.push_str(" -"),
            ':' | '/' | '\\' | '|' => out.push('-'),
            '"' => out.push('\''),
            '?' | '*' | '<' | '>' => {}
            char if char.is_control() => out.push(' '),
            char => out.push(char),
        }
    }
    let one_line = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // A dot at the start hides the file.
    let mut name = one_line.trim_start_matches(['.', ' ']).trim_end();
    if name.len() > LONGEST {
        let end = (0..=LONGEST).rev().find(|at| name.is_char_boundary(*at)).unwrap_or(0);
        name = name[..end].trim_end();
    }
    let name = name.trim_end_matches(['.', ' ']);
    if name.is_empty() { "Untitled".into() } else { name.into() }
}

/// Whether a character is an emoji. Letters, numbers and symbols of any language aren't.
fn is_emoji(char: char) -> bool {
    matches!(char as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x2300..=0x23FF | 0xFE00..=0xFE0F | 0x200D | 0x20E3 | 0xE0020..=0xE007F)
}

/// The name of a file without its extension: the one you wrote, or else your template, or else the title.
pub fn name_for(job: &Job, quality: &str) -> String {
    let Job { probe, choice, list, .. } = job;
    let place = list.as_ref().map(|list| format!("{:0width$}", list.place, width = list.count.to_string().len().max(2)));
    let template = match (&choice.name, &choice.template) {
        (Some(name), _) => name.clone(),
        (None, Some(template)) if !template.trim().is_empty() => {
            let pieces = [
                ("{title}", probe.title.as_str()),
                ("{author}", probe.author.as_deref().unwrap_or_default()),
                ("{date}", probe.published.as_deref().unwrap_or_default()),
                ("{year}", probe.published.as_deref().and_then(|date| date.get(..4)).unwrap_or_default()),
                ("{quality}", quality),
                ("{site}", &probe.site),
                ("{id}", &probe.id),
                ("{list}", list.as_ref().map_or("", |list| &list.title)),
                ("{number}", place.as_deref().unwrap_or_default()),
            ];
            fill(template, &pieces)
        }
        _ => probe.title.clone(),
    };
    let own_number = choice.name.is_none() && choice.template.as_ref().is_some_and(|template| template.contains("{number}"));
    let numbered = match place.filter(|_| choice.number && !own_number) {
        Some(place) => format!("{place} - {template}"),
        None => template,
    };
    clean(&if choice.no_emoji { numbered.chars().filter(|char| !is_emoji(*char)).collect() } else { numbered })
}

/// What joins two pieces of a name.
const JOINTS: [char; 5] = [' ', '-', '_', '·', ','];

/// Fills a template. A piece without a value is removed, with the hyphen, underscore or brackets around it.
fn fill(template: &str, pieces: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some((at, (name, value))) = pieces.iter().filter_map(|piece| Some((rest.find(piece.0)?, piece))).min_by_key(|(at, _)| *at) {
        out.push_str(&rest[..at]);
        rest = &rest[at + name.len()..];
        if !value.is_empty() {
            out.push_str(value);
        } else if rest.starts_with([')', ']']) {
            out.truncate(out.trim_end_matches(JOINTS).len());
            if out.ends_with(['(', '[']) {
                out.pop();
                rest = &rest[1..];
            }
        } else if out.trim_end().is_empty() || out.trim_end().ends_with(['-', '_', '·', ',', '(', '[']) {
            rest = rest.trim_start_matches(JOINTS);
        }
    }
    out.push_str(rest);
    out.trim_matches(JOINTS).into()
}

/// The folder of a download, including the subfolder for its channel, site or type if you sort by one.
pub fn folder_for(job: &Job) -> PathBuf {
    let Job { probe, choice, list, .. } = job;
    let base = PathBuf::from(&choice.folder);
    match choice.sort {
        Sort::None => base,
        Sort::List => list.as_ref().map_or(base.clone(), |list| base.join(clean(&list.title))),
        Sort::Author => base.join(clean(probe.author.as_deref().unwrap_or(&probe.site))),
        Sort::Site => base.join(clean(&probe.site)),
        Sort::Kind => base.join(if choice.take == Take::Sound { "Sound" } else { "Video" }),
    }
}

/// Finds a free name for a group of files that go together: "name", "name 2", "name 3".
/// `endings` are what each file adds, like ".mp4" and ".en.srt".
pub fn free_name(folder: &Path, name: &str, endings: &[String]) -> String {
    let taken = |name: &str| endings.iter().any(|ending| folder.join(format!("{name}{ending}")).exists());
    if !taken(name) {
        return name.into();
    }
    (2..).map(|n| format!("{name} {n}")).find(|name| !taken(name)).expect("there is always a free number")
}

/// Moves a file, also from one disk to another.
pub fn carry(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => carry_across(from, to),
        done => done,
    }
}

fn carry_across(from: &Path, to: &Path) -> io::Result<()> {
    // An unfinished copy has another name.
    let part = to.with_file_name(format!(".{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
    fs::copy(from, &part).and_then(|_| fs::rename(&part, to)).inspect_err(|_| drop(fs::remove_file(&part)))?;
    fs::remove_file(from)
}

/// Gives a file the date when the video came out.
pub fn set_date(path: &Path, day: &str) -> io::Result<()> {
    let Some(seconds) = noon_of(day).and_then(|seconds| u64::try_from(seconds).ok()) else { return Ok(()) };
    fs::File::options().write(true).open(path)?.set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
}

/// Noon UTC of a day like YYYY-MM-DD, in seconds since 1970. At noon, almost every time zone is still on the same day.
pub fn noon_of(day: &str) -> Option<i64> {
    let day = NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?;
    Some(day.and_hms_opt(12, 0, 0)?.and_utc().timestamp())
}

/// The day of a moment, as YYYY-MM-DD in UTC.
pub fn day_of(seconds: f64) -> String {
    DateTime::from_timestamp(seconds.floor() as i64, 0).map(|moment| moment.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

/// Free bytes on the disk of a folder. If the folder doesn't exist, it looks at its closest parent.
pub fn space(folder: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let folder = folder.ancestors().find(|path| path.exists())?;
    let path = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut disk = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` ends in a zero byte and `disk` is only read when the call says it filled it.
    let disk = unsafe { (libc::statvfs(path.as_ptr(), disk.as_mut_ptr()) == 0).then(|| disk.assume_init()) }?;
    #[allow(clippy::unnecessary_cast)] // The sizes of these numbers change from one system to another.
    Some(disk.f_bavail as u64 * disk.f_frsize as u64)
}

/// Moves a file to the Trash, where you can take it back.
pub fn trash(path: &Path) -> io::Result<()> {
    if let (Some(folder), Some(name)) = (crate::system::rehearsal(), path.file_name()) {
        let trash = folder.join("trash");
        fs::create_dir_all(&trash)?;
        return fs::rename(path, trash.join(name));
    }
    trash_of_the_system(path)
}

#[cfg(target_os = "macos")]
fn trash_of_the_system(path: &Path) -> io::Result<()> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).map_err(|error| io::Error::other(error.localizedDescription().to_string()))
}

#[cfg(not(target_os = "macos"))]
fn trash_of_the_system(path: &Path) -> io::Result<()> {
    trash::delete(path).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_written_at_once_stay_whole() {
        let path = std::env::temp_dir().join(format!("offstream-lines-{}", std::process::id()));
        let words = ["one", "two", "three", "four"];
        std::thread::scope(|scope| {
            for word in words {
                let path = &path;
                scope.spawn(move || (0..250).for_each(|_| add_line(path, word).unwrap()));
            }
        });
        let text = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(text.lines().filter(|line| words.contains(line)).count(), 1000);
    }

    #[test]
    fn names_work_on_any_disk() {
        assert_eq!(clean("Sintel: the film"), "Sintel - the film");
        assert_eq!(clean("AC/DC \"live\" 21:30"), "AC-DC 'live' 21-30");
        assert_eq!(clean("What is love?"), "What is love");
        assert_eq!(clean("../../etc/passwd"), "-..-etc-passwd");
        assert_eq!(clean(" \n…  "), "…");
        assert_eq!(clean("???"), "Untitled");
        assert_eq!(clean(". .hidden"), "hidden");
        assert_eq!(clean("canción 日本語 🎵"), "canción 日本語 🎵");
        let long = clean(&"ñ".repeat(300));
        assert!(long.len() <= LONGEST && long.chars().all(|char| char == 'ñ'));
    }

    #[test]
    fn folders_follow_the_order_you_chose() {
        let json = r#"{"title":"a","channel":"AC/DC","extractor_key":"Youtube","formats":[{"format_id":"0","ext":"mp4","vcodec":"avc1","acodec":"mp4a","height":720}]}"#;
        let probe = crate::probe::parse(json, "https://example.com").unwrap();
        let folder = |sort| {
            let choice = Choice { folder: "/out".into(), sort, ..crate::choice::first(&probe, &Settings::default()) };
            let list = Some(InList { title: "Best of".into(), place: 1, count: 2 });
            folder_for(&Job { list, ..Job::new(probe.clone(), choice) }).to_string_lossy().into_owned()
        };
        assert_eq!([Sort::None, Sort::Author, Sort::Site, Sort::Kind, Sort::List].map(folder), ["/out", "/out/AC-DC", "/out/YouTube", "/out/Video", "/out/Best of"]);
    }

    #[test]
    fn a_template_builds_the_name() {
        let probe = Probe { published: Some("2014-11-10".into()), ..Probe::light("https://a.com/1", "Bunny 🐰") };
        let name = |change: &dyn Fn(&mut Choice)| {
            let mut choice = crate::choice::first(&probe, &Settings::default());
            change(&mut choice);
            let list = Some(InList { title: "Films".into(), place: 7, count: 120 });
            name_for(&Job { list, ..Job::new(probe.clone(), choice) }, "1080p")
        };
        let with = |template: &str| name(&|choice| choice.template = Some(template.into()));
        assert_eq!(with("{number}. {title} ({year}) [{quality}]"), "007. Bunny 🐰 (2014) [1080p]");
        // There is no author, so the hyphen is removed too.
        assert_eq!(with("{author} - {title}"), "Bunny 🐰");
        assert_eq!(with("{title} ({author})"), "Bunny 🐰");
        assert_eq!(with("{title} ({author}, {year})"), "Bunny 🐰 (2014)");
        assert_eq!(with("{title} [{year} · {author}]"), "Bunny 🐰 [2014]");
        assert_eq!(with("({author} {title})"), "(Bunny 🐰)");
        assert_eq!(with("  "), "Bunny 🐰");
        assert_eq!(name(&|choice| (choice.number, choice.no_emoji) = (true, true)), "007 - Bunny");
        assert_eq!(name(&|choice| (choice.name, choice.template) = (Some("mine".into()), Some("{id}".into()))), "mine");
    }

    #[test]
    fn a_moment_has_a_day() {
        assert_eq!([-1.0, 0.0, 951_782_400.0, 1_415_620_800.0].map(day_of), ["1969-12-31", "1970-01-01", "2000-02-29", "2014-11-10"]);
        // Some sites give a date that isn't valid.
        assert_eq!(day_of(1e18), "");
        assert_eq!(["2016-02-29", "2015-02-29", "2016", ""].map(noon_of), [Some(1_456_747_200), None, None, None]);
    }

    #[test]
    fn a_file_reaches_another_disk_whole_or_not_at_all() {
        let folder = std::env::temp_dir().join(format!("ytdlp-carry-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&folder).unwrap();
        let [from, to] = ["a.mp4", "b.mp4"].map(|name| folder.join(name));
        let left = || fs::read_dir(&folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();
        fs::write(&from, "film").unwrap();
        // A folder already has that name, so the move fails after the copy.
        fs::create_dir(&to).unwrap();
        assert!(carry_across(&from, &to).is_err());
        assert_eq!(fs::read_to_string(&from).unwrap(), "film");
        assert_eq!(left().len(), 2);
        fs::remove_dir(&to).unwrap();
        carry_across(&from, &to).unwrap();
        assert_eq!((left(), fs::read_to_string(&to).unwrap()), (vec!["b.mp4".to_string()], "film".into()));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let folder = std::env::temp_dir().join(format!("ytdlp-names-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&folder).unwrap();
        let endings = [".mp4".to_string(), ".en.srt".to_string()];
        assert_eq!(free_name(&folder, "a", &endings), "a");
        fs::write(folder.join("a.en.srt"), "").unwrap();
        assert_eq!(free_name(&folder, "a", &endings), "a 2");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_takes_the_day_of_the_video() {
        let path = std::env::temp_dir().join(format!("ytdlp-date-{}", uuid::Uuid::new_v4()));
        fs::write(&path, "").unwrap();
        set_date(&path, "2014-11-10").unwrap();
        let seconds = fs::metadata(&path).unwrap().modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert_eq!(seconds, 1_415_620_800);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn says_how_much_space_is_left() {
        let said = std::process::Command::new("df").args(["-kP", "/tmp"]).output().unwrap().stdout;
        let said: f64 = String::from_utf8_lossy(&said).lines().last().unwrap().split_whitespace().nth(3).unwrap().parse().unwrap();
        let ratio = space(Path::new("/tmp/not/there/yet")).unwrap() as f64 / (said * 1024.0);
        // Other programs write at the same time.
        assert!((0.8..1.2).contains(&ratio), "{ratio}");
    }
}
