//! Downloads one job from start to end: runs yt-dlp, follows what it prints, finishes the files and puts them in their folder.

use crate::args::{self, POSTPROCESS, PROGRESS, Tools, Way};
use crate::types::*;
use crate::{choice, errors, files, finish, gallery, languages, srt};
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

/// How a download is going. Only the fields that changed have a value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub step: Option<Step>,
    pub bytes: Option<u64>,
    pub total: Option<u64>,
    pub speed: Option<f64>,
    pub left: Option<f64>,
    /// How much of a conversion is done, from 0 to 1. It has no bytes to count.
    pub part: Option<f64>,
}

/// What the queue gives to a running download.
pub struct Links<'a> {
    pub progress: &'a (dyn Fn(Progress) + Sync),
    /// Tells the queue which process group is working. It returns false if the download was stopped.
    pub started: &'a (dyn Fn(i32) -> bool + Sync),
    pub log: &'a (dyn Fn(&str) + Sync),
}

pub fn download(job: &Job, tools: &Tools, settings: &Settings, way: &Way, work: &Path, limit: Option<u64>, links: &Links) -> Result<Vec<PathBuf>, Trouble> {
    let plan = choice::plan(&job.probe, &job.choice);
    fs::create_dir_all(work).map_err(|error| Trouble::new(TroubleKind::Folder, error))?;
    if let (Some(need), Some(space)) = (plan.bytes, files::space(work)) {
        let here: u64 = list(work).iter().filter_map(|path| Some(fs::metadata(path).ok()?.len())).sum();
        if need.saturating_sub(here) > space {
            return Err(Trouble::new(TroubleKind::Space, format!("The download needs {need} bytes and the disk has {space} free")));
        }
    }

    if job.probe.photos.is_some() {
        let program = tools.gallery.as_ref().ok_or_else(|| Trouble::new(TroubleKind::Photos, "gallery-dl isn't installed"))?;
        let photos = gallery::download(program, job, settings, way, work, links)?;
        (links.progress)(Progress { step: Some(Step::Moving), ..Default::default() });
        return deliver(job, &plan, &Parts::from([("whole".into(), gallery::endings(photos))]));
    }

    let args = args::to_run(job, &plan, tools, settings, way, work, limit);
    (links.log)(&format!("yt-dlp {}", args.join(" ")));
    let mut meter = Meter::new(&job.choice.clips, plan.bytes);
    let mut command = Command::new(&tools.ytdlp);
    command.args(args);
    run(command, way.secrets.as_deref(), settings.low_priority, links, |line| {
        if let Some(progress) = meter.read(line) {
            (links.progress)(progress);
        }
    })?;

    let mut parts = parts(work);
    if parts.is_empty() {
        return Err(Trouble::new(TroubleKind::Unknown, "yt-dlp finished but didn't save any file"));
    }
    if parts.keys().any(|name| name.starts_with("chapter-")) {
        // The chapters are the whole video already.
        if let Some(files) = parts.get_mut("whole") {
            files.retain(|(_, ending)| !is_media(ending));
        }
        parts.retain(|_, files| !files.is_empty());
    }
    if let Some(ffmpeg) = &tools.ffmpeg {
        cut_subtitles(job, &plan, ffmpeg, &mut parts, settings, links)?;
        let bench = finish::Bench { job, ffmpeg, settings, links };
        finish::join(&bench, &mut parts)?;
        if job.choice.take == Take::Both {
            split_sound(job, &plan, ffmpeg, &mut parts, settings, links)?;
        }
        finish::convert(&bench, &mut parts)?;
    }
    finish::write_texts(job, &mut parts)?;
    if parts.is_empty() {
        return Err(Trouble::new(TroubleKind::Gone, "This link doesn't have what you chose to save"));
    }
    (links.progress)(Progress { step: Some(Step::Moving), ..Default::default() });
    deliver(job, &plan, &parts)
}

/// Whether an extension is for video or audio. Subtitles, covers and other extras aren't.
pub fn is_media(ending: &str) -> bool {
    ![".srt", ".txt", ".json", ".description", ".jpg", ".png", ".webp", ".lrc", ".nfo"].iter().any(|other| ending.ends_with(other))
}

/// Runs a program in its own process group, so stopping it also stops the ffmpeg that it started.
/// `tell` goes to its standard input.
pub fn run(mut command: Command, tell_it: Option<&str>, low_priority: bool, links: &Links, mut each: impl FnMut(&str)) -> Result<(), Trouble> {
    command.stdin(if tell_it.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    // English messages, because the app looks for them.
    command.env("LC_ALL", "en_US.UTF-8");
    if low_priority {
        // SAFETY: setpriority is safe to call between fork and exec.
        unsafe { command.pre_exec(|| if libc::setpriority(libc::PRIO_PROCESS, 0, 10) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }) };
    }
    let mut child = command.spawn().map_err(|error| Trouble::new(TroubleKind::Engine, format!("{}: {error}", command.get_program().to_string_lossy())))?;
    let group = child.id() as i32;
    if !(links.started)(group) {
        stop(group);
    }
    if let (Some(text), Some(mut input)) = (tell_it, child.stdin.take()) {
        // If the program ends before it reads this, its own output says why.
        let _ = std::io::Write::write_all(&mut input, text.as_bytes());
    }

    let (tell, lines) = mpsc::channel();
    let readers = [
        child.stdout.take().map(|from| follow(from, false, tell.clone())),
        child.stderr.take().map(|from| follow(from, true, tell)),
    ];
    let mut complaints: Vec<String> = vec![];
    let mut last = VecDeque::new();
    for (is_error, line) in lines {
        each(&line);
        if !is_error {
            continue;
        }
        if line.starts_with("ERROR") || line.starts_with("WARNING") {
            (links.log)(&line);
            complaints.push(line);
        } else if let Some((_, why)) = line.split_once("Server returned ") {
            // yt-dlp only says that ffmpeg failed. This line of ffmpeg's has the reason.
            complaints.push(format!("ERROR: Server returned {why}"));
        } else if !line.contains("http") {
            // ffmpeg prints addresses that contain your IP, so the app keeps them out of messages and logs.
            if last.len() == 6 {
                last.pop_front();
            }
            last.push_back(line);
        }
    }
    if !complaints.iter().any(|line| line.starts_with("ERROR")) {
        complaints.extend(last);
    }
    for reader in readers.into_iter().flatten() {
        let _ = reader.join();
    }
    let status = child.wait().map_err(|error| Trouble::new(TroubleKind::Engine, error))?;
    if status.success() { Ok(()) } else { Err(errors::read(&complaints.join("\n"))) }
}

/// Stops a program and all that it started.
pub fn stop(group: i32) {
    // SAFETY: a signal to a group that has already ended does nothing.
    unsafe { libc::killpg(group, libc::SIGTERM) };
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_secs(3));
        unsafe { libc::killpg(group, libc::SIGKILL) };
    });
}

/// Sends each line. ffmpeg ends its progress lines with a carriage return.
fn follow(mut from: impl Read + Send + 'static, is_error: bool, tell: mpsc::Sender<(bool, String)>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut chunk = [0; 8192];
        let mut line = vec![];
        while let Ok(read @ 1..) = from.read(&mut chunk) {
            for byte in &chunk[..read] {
                if !matches!(byte, b'\n' | b'\r') {
                    line.push(*byte);
                } else if !line.is_empty() {
                    let _ = tell.send((is_error, String::from_utf8_lossy(&line).into_owned()));
                    line.clear();
                }
            }
        }
        if !line.is_empty() {
            let _ = tell.send((is_error, String::from_utf8_lossy(&line).into_owned()));
        }
    })
}

/// Adds up the files of one download: the picture, then the sound, or one clip after another.
struct Meter {
    clips: Vec<Clip>,
    clip: usize,
    total: Option<u64>,
    /// Bytes of the finished files.
    done: u64,
}

impl Meter {
    fn new(clips: &[Clip], total: Option<u64>) -> Self {
        Self { clips: clips.to_vec(), clip: 0, total, done: 0 }
    }

    fn read(&mut self, line: &str) -> Option<Progress> {
        if let Some(rest) = line.strip_prefix(PROGRESS) {
            return self.file(rest);
        }
        if let Some(name) = line.strip_prefix(POSTPROCESS) {
            let step = match name.trim() {
                "Merger" => Step::Joining,
                "ExtractAudio" | "VideoRemuxer" | "VideoConvertor" => Step::Converting,
                _ => return None,
            };
            return Some(Progress { step: Some(step), ..Default::default() });
        }
        if !self.clips.is_empty() {
            if line.starts_with("[download] Destination:") {
                self.clip += 1;
                return Some(Progress { step: Some(Step::Picture), ..Default::default() });
            }
            return self.clip_time(line);
        }
        None
    }

    fn file(&mut self, rest: &str) -> Option<Progress> {
        let [codec, status, bytes, total, estimate, speed] = rest.split('|').collect::<Vec<_>>()[..] else { return None };
        let number = |text: &str| text.trim().parse::<f64>().ok();
        let bytes = number(bytes)? as u64;
        let size = number(total).or(number(estimate)).map(|size| size as u64);
        let so_far = self.done + bytes;
        if status == "finished" {
            self.done = so_far;
        }
        // The size was an estimate, and the files can be larger.
        let total = self.total.max(Some(self.done.max(so_far)).filter(|_| self.total.is_some())).or(size.map(|size| self.done + size));
        let speed = number(speed);
        Some(Progress {
            step: Some(if codec == "none" { Step::Sound } else { Step::Picture }),
            bytes: Some(so_far),
            total,
            speed,
            left: speed.zip(total).filter(|(speed, _)| *speed > 0.0).map(|(speed, total)| total.saturating_sub(so_far) as f64 / speed),
            part: None,
        })
    }

    /// ffmpeg downloads the clips and only says which second it is at.
    fn clip_time(&mut self, line: &str) -> Option<Progress> {
        let value = |name: &str| line.split_once(name).map(|(_, rest)| rest.split_whitespace().next().unwrap_or_default());
        let at = value(" time=")?.split(':').try_fold(0.0, |sum, part| Some(sum * 60.0 + part.parse::<f64>().ok()?))?;
        let length = |clip: &Clip| clip.to - clip.from;
        let all: f64 = self.clips.iter().map(length).sum();
        let current = self.clip.clamp(1, self.clips.len()) - 1;
        let seconds = self.clips[..current].iter().map(length).sum::<f64>() + at.clamp(0.0, length(&self.clips[current]));
        let pace = value(" speed=").and_then(|text| text.trim_end_matches('x').parse::<f64>().ok()).filter(|pace| *pace > 0.0);
        Some(Progress {
            step: Some(Step::Picture),
            bytes: self.total.map(|total| (total as f64 * seconds / all) as u64),
            total: self.total,
            speed: None,
            left: pace.map(|pace| (all - seconds) / pace),
            part: None,
        })
    }
}

fn list(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect()
}

/// The finished files, grouped by the part of the video they belong to: "whole", or "part-000060000-000075000".
/// Each file keeps the rest of its name, like ".mp4" or ".en.srt".
pub type Parts = BTreeMap<String, Vec<(PathBuf, String)>>;

/// The clip that a part belongs to. Its name has the times in milliseconds, give or take one.
pub fn clip_of(part: &str, clips: &[Clip]) -> Option<Clip> {
    let mut times = part.strip_prefix("part-")?.split('-').filter_map(|time| time.parse::<f64>().ok());
    let (from, to) = (times.next()?, times.next()?);
    clips.iter().find(|clip| (clip.from * 1000.0 - from).abs() < 2.0 && (clip.to * 1000.0 - to).abs() < 2.0).copied()
}

fn parts(work: &Path) -> Parts {
    let mut parts = Parts::new();
    for path in list(work) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let unfinished = [".part", ".ytdl", ".temp.", ".part-Frag"].iter().any(|mark| name.contains(mark));
        let Some(dot) = name.find('.').filter(|_| !unfinished) else { continue };
        parts.entry(name[..dot].into()).or_default().push((path, name[dot..].into()));
    }
    for files in parts.values_mut() {
        // The video goes first, because it is the one that opens.
        files.sort_by_key(|(_, ending)| (!is_media(ending), ending.clone()));
    }
    parts
}

/// Cuts the subtitles of each clip and, if you asked for it, puts them in the video.
fn cut_subtitles(job: &Job, plan: &Plan, ffmpeg: &Path, parts: &mut Parts, settings: &Settings, links: &Links) -> Result<(), Trouble> {
    let clips = &job.choice.clips;
    let Some(chosen) = job.choice.subtitles.as_ref().filter(|_| !clips.is_empty()) else { return Ok(()) };
    let failed = |error: std::io::Error| Trouble::new(TroubleKind::Unknown, error);
    for (part, files) in parts.iter_mut() {
        let Some(clip) = clip_of(part, clips) else { continue };
        for (path, _) in files.iter().filter(|(_, ending)| ending.ends_with(".srt")) {
            fs::write(path, srt::cut(&fs::read_to_string(path).map_err(failed)?, clip)).map_err(failed)?;
        }
        let subtitles: Vec<(PathBuf, String)> = files.iter().filter(|(_, ending)| ending.ends_with(".srt")).cloned().collect();
        if chosen.place != Place::Inside || job.choice.join || subtitles.is_empty() || !is_media(&files[0].1) {
            continue;
        }
        let video = files[0].0.clone();
        let joined = video.with_file_name(format!("joined.{}", plan.ext));
        let mut command = Command::new(ffmpeg);
        command.args(["-y", "-loglevel", "error", "-i"]).arg(&video);
        for (path, _) in &subtitles {
            command.arg("-i").arg(path);
        }
        command.args(["-map", "0"]);
        for (at, (_, ending)) in subtitles.iter().enumerate() {
            let language = ending.trim_start_matches('.').trim_end_matches(".srt");
            command.args(["-map", &format!("{}", at + 1), &format!("-metadata:s:s:{at}"), &format!("language={}", languages::long(language))]);
        }
        let codec = match plan.ext.as_str() {
            "mp4" | "mov" | "m4v" => "mov_text",
            "webm" => "webvtt",
            _ => "srt",
        };
        command.args(["-c", "copy", "-c:s", codec]).arg(&joined);
        (links.progress)(Progress { step: Some(Step::Joining), ..Default::default() });
        run(command, None, settings.low_priority, links, |_| {})?;
        // `write_texts` deletes the separate subtitle files, and reads them first if you want the transcript.
        fs::rename(&joined, &video).map_err(failed)?;
    }
    Ok(())
}

/// Saves the video's audio in a separate file.
fn split_sound(job: &Job, plan: &Plan, ffmpeg: &Path, parts: &mut Parts, settings: &Settings, links: &Links) -> Result<(), Trouble> {
    let source = plan.sounds.first();
    let codec = source.map_or(SoundCodec::Aac, |one| one.codec);
    let ending = format!(".{}", choice::sound_ext(job.choice.sound_format, source));
    let how: &[&str] = match (job.choice.sound_format, codec) {
        (SoundFormat::Original, _) | (SoundFormat::M4a, SoundCodec::Aac) | (SoundFormat::Opus, SoundCodec::Opus) | (SoundFormat::Mp3, SoundCodec::Mp3) => &["copy"],
        _ => finish::sound_codec(&ending),
    };
    for (part, files) in parts.iter_mut().filter(|(_, files)| is_media(&files[0].1)) {
        let video = files[0].0.clone();
        let sound = video.with_file_name(format!("{part}{ending}"));
        (links.progress)(Progress { step: Some(Step::Converting), ..Default::default() });
        let mut command = Command::new(ffmpeg);
        command.args(["-y", "-loglevel", "error", "-i"]).arg(&video).args(["-map", "0:a:0", "-c:a"]).args(how).arg(&sound);
        run(command, None, settings.low_priority, links, |_| {})?;
        files.insert(1, (sound, ending.clone()));
    }
    Ok(())
}

/// Gives the files their names and moves them to the folder you chose.
fn deliver(job: &Job, plan: &Plan, parts: &Parts) -> Result<Vec<PathBuf>, Trouble> {
    let Job { probe, choice, .. } = job;
    let folder = files::folder_for(job);
    let failed = |error: std::io::Error| {
        let kind = if error.kind() == std::io::ErrorKind::StorageFull { TroubleKind::Space } else { TroubleKind::Folder };
        Trouble::new(kind, format!("{}: {error}", folder.display()))
    };
    fs::create_dir_all(&folder).map_err(failed)?;
    let title = files::name_for(job, &plan.picture.as_ref().map(choice::quality_name).unwrap_or_default());
    let mut done = vec![];
    for (part, files) in parts {
        let chapter = part.strip_prefix("chapter-").and_then(|number| number.parse::<usize>().ok());
        let name = match (clip_of(part, &choice.clips), chapter) {
            (Some(clip), _) => format!("{title} {}-{}", spoken(clip.from), spoken(clip.to)),
            (_, Some(number)) => {
                let chapter = probe.chapters.get(number - 1).map(|one| one.title.as_str()).unwrap_or_default();
                files::clean(&format!("{title} - {number:02} {chapter}"))
            }
            _ => title.clone(),
        };
        let endings: Vec<String> = files.iter().map(|(_, ending)| ending.clone()).collect();
        let name = files::free_name(&folder, &name, &endings);
        for (path, ending) in files {
            let to = folder.join(format!("{name}{ending}"));
            files::carry(path, &to).map_err(failed)?;
            if let (FileDate::Published, Some(day)) = (choice.date, &probe.published) {
                // Some disks can't store dates. The download is still good.
                let _ = files::set_date(&to, day);
            }
            done.push(to);
        }
    }
    Ok(done)
}

/// Turns 75.4 into "1.15", because a file name can't have a colon.
fn spoken(seconds: f64) -> String {
    let all = seconds as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 { format!("{hours}.{minutes:02}.{seconds:02}") } else { format!("{minutes}.{seconds:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_picture_and_the_sound() {
        let mut meter = Meter::new(&[], Some(1000));
        let first = meter.read("@progress avc1|downloading|400|800|NA|100").unwrap();
        assert_eq!((first.step, first.bytes, first.total, first.left), (Some(Step::Picture), Some(400), Some(1000), Some(6.0)));
        meter.read("@progress avc1|finished|800|800|NA|100").unwrap();
        let sound = meter.read("@progress none|downloading|50|200|NA|NA").unwrap();
        assert_eq!((sound.step, sound.bytes, sound.speed), (Some(Step::Sound), Some(850), None));
        let more = meter.read("@progress none|finished|400|400|NA|NA").unwrap();
        assert_eq!((more.bytes, more.total), (Some(1200), Some(1200)));
    }

    #[test]
    fn without_a_guess_the_file_says_its_size() {
        let mut meter = Meter::new(&[], None);
        assert_eq!(meter.read("@progress avc1|downloading|10|NA|90.5|5").unwrap().total, Some(90));
        assert_eq!(meter.read("[youtube] abc: Downloading webpage"), None);
        assert_eq!(meter.read("@process Merger").unwrap().step, Some(Step::Joining));
    }

    #[test]
    fn counts_the_clips_by_their_seconds() {
        let mut meter = Meter::new(&[Clip { from: 0.0, to: 10.0 }, Clip { from: 50.0, to: 80.0 }], Some(400));
        assert_eq!(meter.read("[download] Destination: a").unwrap().step, Some(Step::Picture));
        assert_eq!(meter.read("frame= 10 size= 9KiB time=00:00:05.00 bitrate=1 speed=2.5x").unwrap().bytes, Some(50));
        meter.read("[download] Destination: b");
        let second = meter.read("frame= 10 size= 9KiB time=00:00:10.00 bitrate=1 speed=  2x").unwrap();
        assert_eq!((second.bytes, second.left), (Some(200), Some(10.0)));
        // Before it starts there is no speed or time left.
        assert_eq!(meter.read("frame= 0 size= 0KiB time=00:00:00.00 bitrate=1 speed=0x").unwrap().left, None);
    }

    #[test]
    fn finds_the_clip_of_a_file() {
        let clips = [Clip { from: 100.0, to: 110.5 }, Clip { from: 60.1, to: 75.0 }];
        assert_eq!(clip_of("part-000060099-000075000", &clips), Some(clips[1]));
        assert_eq!(clip_of("whole", &clips), None);
        // Two clips that start or end at the same time are still two clips.
        let close = [Clip { from: 5.0, to: 9.0 }, Clip { from: 5.0, to: 7.0 }, Clip { from: 6.0, to: 7.0 }];
        assert_eq!(["part-000005000-000007000", "part-000006000-000007000"].map(|part| clip_of(part, &close)), [Some(close[1]), Some(close[2])]);
    }

    #[test]
    fn says_each_step_until_the_files_are_in_place() {
        let (room, ffmpeg) = crate::finish::tests::bench();
        let settings = Settings { folder: room.join("out").to_string_lossy().into(), ..Default::default() };
        let json = r#"{"title":"film","formats":[{"format_id":"0","ext":"mp4","vcodec":"avc1","acodec":"mp4a","height":720}]}"#;
        let probe = crate::probe::parse(json, "https://fake.test/film").unwrap();
        let job = Job::new(probe.clone(), Choice { take: Take::Both, ..choice::first(&probe, &settings) });
        let said = std::sync::Mutex::new(vec![]);
        let links = Links { progress: &|progress| said.lock().unwrap().extend(progress.step), started: &|_| true, log: &|_| {} };
        let steps = || {
            let mut steps = std::mem::take(&mut *said.lock().unwrap());
            steps.dedup();
            steps
        };
        let ytdlp = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fake-ytdlp.sh").into();
        let tools = Tools { ytdlp, deno: None, ffmpeg: Some(ffmpeg.clone()), gallery: None };
        let done = download(&job, &tools, &settings, &Way::default(), &room.join("work"), None, &links).unwrap();
        assert_eq!(steps(), [Step::Picture, Step::Converting, Step::Moving]);
        assert!(done.iter().all(|file| file.exists()));

        // The subtitles go inside each clip only when you want them there.
        let clip = Clip { from: 0.0, to: 4.0 };
        for (place, expected) in [(Place::Inside, vec![Step::Joining]), (Place::Beside, vec![])] {
            let subtitles = Some(SubtitleChoice { languages: vec!["en".into()], place });
            let job = Job::new(probe.clone(), Choice { clips: vec![clip], subtitles, ..job.choice.clone() });
            let files = [(".mp4", "video"), (".en.srt", "1\n00:00:01,000 --> 00:00:02,000\nhello\n")].map(|(ending, text)| {
                let path = room.join(format!("part{ending}"));
                fs::write(&path, text).unwrap();
                (path, ending.to_string())
            });
            let mut parts = Parts::from([("part-000000000-000004000".into(), files.to_vec())]);
            cut_subtitles(&job, &choice::plan(&probe, &job.choice), &ffmpeg, &mut parts, &settings, &links).unwrap();
            assert_eq!(steps(), expected, "{place:?}");
        }
        fs::remove_dir_all(&room).unwrap();
    }

    #[test]
    fn a_time_fits_in_a_name() {
        assert_eq!((spoken(75.4), spoken(3675.0)), ("1.15".into(), "1.01.15".into()));
    }
}
