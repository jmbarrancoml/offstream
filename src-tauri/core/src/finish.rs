//! What happens to the files between yt-dlp and your folder: joining, converting and writing texts.

use crate::args;
use crate::feed::escape;
use crate::runner::{Links, Parts, Progress, is_media, run};
use crate::srt::{self, Line};
use crate::types::*;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What every step needs.
pub struct Bench<'a> {
    pub job: &'a Job,
    pub ffmpeg: &'a Path,
    pub settings: &'a Settings,
    pub links: &'a Links<'a>,
}

fn failed(error: impl ToString) -> Trouble {
    Trouble::new(TroubleKind::Unknown, error)
}

/// Puts all the clips in one file, with their subtitles one after another.
pub fn join(bench: &Bench, parts: &mut Parts) -> Result<(), Trouble> {
    let clips: Vec<&PathBuf> = parts.iter().filter(|(name, _)| name.starts_with("part-")).filter_map(|(_, files)| files.iter().find(|(_, ending)| is_media(ending)).map(|(path, _)| path)).collect();
    if !bench.job.choice.join || clips.len() < 2 {
        return Ok(());
    }
    (bench.links.progress)(Progress { step: Some(Step::Joining), ..Default::default() });
    let work = clips[0].parent().unwrap_or(Path::new("."));
    let ending = format!(".{}", clips[0].extension().unwrap_or_default().to_string_lossy());
    // The names come from the app, so they have no quotes to take care of.
    let list: String = clips.iter().map(|path| format!("file '{}'\n", path.file_name().unwrap_or_default().to_string_lossy())).collect();
    fs::write(work.join("clips.txt"), list).map_err(failed)?;
    let whole = work.join(format!("whole{ending}"));
    let mut command = Command::new(bench.ffmpeg);
    command.current_dir(work).args(["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", "clips.txt", "-map", "0", "-c", "copy"]).arg(&whole);
    run(command, None, bench.settings.low_priority, bench.links, |_| {})?;

    let mut files = vec![(whole, ending)];
    let lengths: Vec<f64> = parts.keys().filter_map(|name| crate::runner::clip_of(name, &bench.job.choice.clips)).map(|clip| clip.to - clip.from).collect();
    let mut texts: Vec<(String, Vec<Line>)> = vec![];
    let mut start = 0.0;
    for (files, length) in parts.values().zip(lengths) {
        for (path, ending) in files.iter().filter(|(_, ending)| ending.ends_with(".srt")) {
            let lines = srt::lines(&fs::read_to_string(path).map_err(failed)?).into_iter().map(|line| Line { from: line.from + start, to: line.to + start, ..line });
            match texts.iter_mut().find(|(one, _)| one == ending) {
                Some((_, all)) => all.extend(lines),
                None => texts.push((ending.clone(), lines.collect())),
            }
        }
        start += length;
    }
    for (ending, lines) in texts {
        let path = work.join(format!("whole{ending}"));
        fs::write(&path, srt::write(&lines)).map_err(failed)?;
        files.push((path, ending));
    }
    for (path, _) in parts.values().flatten() {
        let _ = fs::remove_file(path);
    }
    parts.clear();
    parts.insert("whole".into(), files);
    Ok(())
}

/// The options of ffmpeg that turn a file into another, and the ending of the result.
#[derive(Debug, PartialEq)]
struct Recipe {
    options: Vec<String>,
    ending: String,
}

/// Works out how to convert one file. None when it can stay as it is.
fn recipe(choice: &Choice, ending: &str, seconds: Option<f64>, burn: Option<&str>) -> Option<Recipe> {
    let is_sound = [".mp3", ".m4a", ".opus", ".flac", ".wav"].contains(&ending);
    let mut picture: Vec<String> = vec![];
    let mut sound: Vec<String> = vec![];
    if !is_sound {
        match choice.shape {
            Shape::Original => {}
            Shape::Square => picture.push("crop='min(iw,ih)':'min(iw,ih)'".into()),
            Shape::Vertical => picture.push("crop='min(iw,ih*9/16)':'min(ih,iw*16/9)'".into()),
        }
        if let Some(file) = burn {
            picture.push(format!("subtitles={file}"));
        }
        if choice.tempo != 1.0 {
            picture.push(format!("setpts=PTS/{}", choice.tempo));
        }
    } else if choice.no_silence {
        sound.push("silenceremove=stop_periods=-1:stop_duration=0.6:stop_threshold=-45dB".into());
    }
    if choice.tempo != 1.0 {
        sound.push(format!("atempo={}", choice.tempo));
    }
    if choice.even {
        // What Spotify and YouTube aim for, more or less.
        sound.push("loudnorm=I=-14:TP=-1.5:LRA=11".into());
    }

    let mut options: Vec<String> = vec![];
    let mut add = |items: &[&str]| options.extend(items.iter().map(|one| one.to_string()));
    if is_sound {
        if sound.is_empty() {
            return None;
        }
        add(&["-map", "0:a:0"]);
        if matches!(ending, ".mp3" | ".m4a" | ".flac") {
            // The cover travels as a picture.
            add(&["-map", "0:v?", "-c:v", "copy", "-disposition:v", "attached_pic"]);
        }
        add(&["-af", &sound.join(","), "-c:a"]);
        add(sound_codec(ending));
        return Some(Recipe { options, ending: ending.into() });
    }
    if choice.target == Target::Gif {
        picture.push("fps=12,scale='min(480,iw)':-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse".into());
        add(&["-map", "0:v:0", "-vf", &picture.join(","), "-loop", "0"]);
        return Some(Recipe { options, ending: ".gif".into() });
    }
    if choice.target == Target::None && picture.is_empty() && sound.is_empty() {
        return None;
    }

    add(&["-map", "0:v:0", "-map", "0:a?"]);
    let mut ending = ending.to_string();
    if choice.target == Target::None && picture.is_empty() {
        add(&["-map", "0:s?", "-c", "copy"]);
    } else {
        ending = if choice.target == Target::Editing { ".mov" } else { ".mp4" }.into();
        // H.264 can't have an odd number of lines.
        picture.push(if choice.target == Target::Chat { "scale='trunc(min(1280,iw)/2)*2':-2".into() } else { "scale='trunc(iw/2)*2':'trunc(ih/2)*2'".into() });
        add(&["-vf", &picture.join(",")]);
        match (choice.target, seconds) {
            (Target::Editing, _) if cfg!(target_os = "macos") => add(&["-c:v", "prores_videotoolbox", "-profile:v", "standard"]),
            (Target::Editing, _) => add(&["-c:v", "prores_ks", "-profile:v", "2", "-pix_fmt", "yuv422p10le"]),
            (Target::Chat, Some(seconds)) => {
                // WhatsApp takes videos of up to 16 MB, and the sound needs its part.
                let kbps = (15_000.0 * 8.0 / seconds.max(1.0) - 96.0).clamp(120.0, 2500.0) as u32;
                add(&["-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p", "-b:v", &format!("{kbps}k"), "-maxrate", &format!("{}k", kbps * 5 / 4), "-bufsize", &format!("{}k", kbps * 2)]);
            }
            _ if cfg!(target_os = "macos") => add(&["-c:v", "h264_videotoolbox", "-q:v", "65", "-pix_fmt", "yuv420p"]),
            _ => add(&["-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p"]),
        }
        if ending == ".mp4" {
            add(&["-movflags", "+faststart"]);
        }
    }
    if !sound.is_empty() {
        add(&["-af", &sound.join(",")]);
    }
    if !sound.is_empty() || !picture.is_empty() {
        match (choice.target, ending.as_str()) {
            (Target::Editing, _) => add(&["-c:a", "pcm_s16le"]),
            (Target::Chat, _) => add(&["-c:a", "aac", "-b:a", "96k", "-ac", "2"]),
            (_, ".webm") => add(&["-c:a", "libopus", "-b:a", "160k"]),
            _ => add(&["-c:a", "aac", "-b:a", "192k"]),
        }
    }
    Some(Recipe { options, ending })
}

/// The encoder of ffmpeg for the ending of a sound file, with its quality.
pub fn sound_codec(ending: &str) -> &'static [&'static str] {
    match ending.trim_start_matches('.') {
        "mp3" => &["libmp3lame", "-q:a", "0"],
        "opus" => &["libopus", "-b:a", "160k"],
        "flac" => &["flac"],
        "wav" => &["pcm_s16le"],
        _ => &["aac", "-b:a", "192k"],
    }
}

/// Converts each video or sound to what you asked for.
pub fn convert(bench: &Bench, parts: &mut Parts) -> Result<(), Trouble> {
    let choice = &bench.job.choice;
    let burns = choice.subtitles.as_ref().is_some_and(|chosen| chosen.place == Place::Burned);
    let duration = bench.job.probe.duration;
    for (name, files) in parts.iter_mut() {
        let Some(at) = files.iter().position(|(_, ending)| is_media(ending)) else { continue };
        let (path, ending) = files[at].clone();
        let work = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let text = files.iter().position(|(_, ending)| burns && ending.ends_with(".srt"));
        if let Some(text) = text {
            // A plain name, because the filter gives a meaning to colons and quotes.
            fs::rename(&files[text].0, work.join("burn.srt")).map_err(failed)?;
        }
        let clip = crate::runner::clip_of(name, &choice.clips).map(|clip| clip.to - clip.from);
        let all_clips = || (!choice.clips.is_empty()).then(|| choice.clips.iter().map(|clip| clip.to - clip.from).sum::<f64>());
        let seconds = clip.or_else(all_clips).or(duration);
        let Some(recipe) = recipe(choice, &ending, seconds, text.map(|_| "burn.srt")) else { continue };

        (bench.links.progress)(Progress { step: Some(Step::Converting), ..Default::default() });
        let made = work.join(format!("converted{}", recipe.ending));
        let mut command = Command::new(bench.ffmpeg);
        command.current_dir(&work).args(["-y", "-loglevel", "error", "-progress", "pipe:1", "-nostats", "-i"]).arg(&path).args(&recipe.options).arg(&made);
        run(command, None, bench.settings.low_priority, bench.links, |line| {
            let done = line.strip_prefix("out_time_us=").and_then(|time| time.trim().parse::<f64>().ok()).map(|time| time / 1e6);
            if let Some((done, seconds)) = done.zip(seconds.map(|seconds| seconds / choice.tempo)).filter(|(_, seconds)| *seconds > 0.0) {
                let part = (done / seconds).clamp(0.0, 1.0);
                (bench.links.progress)(Progress { step: Some(Step::Converting), part: Some(part), ..Default::default() });
            }
        })?;
        fs::remove_file(&path).map_err(failed)?;
        let new = work.join(format!("{name}{}", recipe.ending));
        fs::rename(&made, &new).map_err(failed)?;
        files[at] = (new, recipe.ending);
        if let Some(text) = text {
            files.remove(text);
            let _ = fs::remove_file(work.join("burn.srt"));
        }
    }
    Ok(())
}

/// Turns what yt-dlp left beside the video into files that a person can read.
pub fn write_texts(job: &Job, parts: &mut Parts) -> Result<(), Trouble> {
    let Job { probe, choice, .. } = job;
    let wants = |one: Extra| choice.extras.contains(&one);
    // Subtitles that came for something else: to go inside, to burn or to write the text.
    let borrowed = match choice.subtitles.as_ref().filter(|chosen| !chosen.languages.is_empty()) {
        Some(chosen) => chosen.place != Place::Beside,
        None => wants(Extra::Transcript) || wants(Extra::Lyrics),
    };
    let spoken = choice.subtitles.as_ref().and_then(|chosen| chosen.languages.first().cloned()).or_else(|| args::spoken_subtitle(probe));
    for (name, files) in parts.iter_mut() {
        let Some(work) = files[0].0.parent().map(Path::to_path_buf) else { continue };
        let mut made: Vec<(String, String)> = vec![];
        let text = files.iter().find(|(_, ending)| ending.ends_with(".srt") && spoken.as_ref().is_none_or(|spoken| *ending == format!(".{spoken}.srt"))).or_else(|| files.iter().find(|(_, ending)| ending.ends_with(".srt")));
        if let Some((path, _)) = text.filter(|_| wants(Extra::Transcript) || wants(Extra::Lyrics)) {
            let lines = srt::lines(&fs::read_to_string(path).map_err(failed)?);
            if wants(Extra::Transcript) {
                made.push((".txt".into(), srt::to_text(&lines)));
            }
            if wants(Extra::Lyrics) {
                made.push((".lrc".into(), srt::to_lyrics(&lines, &probe.title, probe.author.as_deref())));
            }
        }
        if let Some((path, _)) = files.iter().find(|(_, ending)| ending == ".info.json") {
            let info: Value = serde_json::from_slice(&fs::read(path).map_err(failed)?).unwrap_or_default();
            if wants(Extra::Comments) {
                made.push((".comments.txt".into(), comments(&info)));
            }
        }
        if let Some((path, _)) = files.iter().find(|(_, ending)| ending.contains("live_chat")) {
            made.push((".chat.txt".into(), chat(&fs::read_to_string(path).map_err(failed)?)));
        }
        if wants(Extra::Nfo) {
            made.push((".nfo".into(), nfo(job)));
        }
        files.retain(|(path, ending)| {
            let stays = match ending.as_str() {
                ".info.json" => wants(Extra::Info),
                ending if ending.contains("live_chat") => false,
                ending if ending.ends_with(".srt") => !borrowed,
                _ => true,
            };
            if !stays {
                let _ = fs::remove_file(path);
            }
            stays
        });
        for file in files.iter_mut().filter(|(_, ending)| ending == ".description") {
            file.1 = ".description.txt".into();
        }
        for (ending, text) in made {
            let path = work.join(format!("{name}{ending}"));
            fs::write(&path, text).map_err(failed)?;
            files.push((path, ending));
        }
    }
    parts.retain(|_, files| !files.is_empty());
    Ok(())
}

/// The comments, with each answer under its question.
fn comments(info: &Value) -> String {
    let all: Vec<&Value> = info["comments"].as_array().into_iter().flatten().collect();
    let say = |one: &Value, indent: &str| {
        let when = one["timestamp"].as_f64().map(crate::files::day_of).unwrap_or_default();
        let likes = one["like_count"].as_u64().filter(|likes| *likes > 0).map(|likes| format!(" · {likes} likes")).unwrap_or_default();
        let text = one["text"].as_str().unwrap_or_default().replace('\n', &format!("\n{indent}"));
        format!("{indent}{} · {when}{likes}\n{indent}{text}\n\n", one["author"].as_str().unwrap_or("Unknown"))
    };
    let mut out = String::new();
    for one in all.iter().filter(|one| one["parent"].as_str().is_none_or(|parent| parent == "root")) {
        out.push_str(&say(one, ""));
        for answer in all.iter().filter(|answer| answer["parent"] == one["id"] && !one["id"].is_null()) {
            out.push_str(&say(answer, "    "));
        }
    }
    out
}

/// The chat of a live video: "0:15 Ana: hello". Each line of the file is a message of YouTube.
fn chat(lines: &str) -> String {
    let mut out = String::new();
    for line in lines.lines() {
        let Ok(message) = serde_json::from_str::<Value>(line) else { continue };
        for action in message["replayChatItemAction"]["actions"].as_array().into_iter().flatten().chain([&message]) {
            let item = &action["addChatItemAction"]["item"];
            let Some(said) = ["liveChatTextMessageRenderer", "liveChatPaidMessageRenderer"].iter().map(|kind| &item[*kind]).find(|said| said.is_object()) else { continue };
            let text: String = said["message"]["runs"].as_array().into_iter().flatten().map(|run| run["text"].as_str().or(run["emoji"]["shortcuts"][0].as_str()).unwrap_or_default()).collect();
            let when = said["timestampText"]["simpleText"].as_str().unwrap_or_default();
            out.push_str(format!("{when} {}: {text}\n", said["authorName"]["simpleText"].as_str().unwrap_or("Unknown")).trim_start());
        }
    }
    out
}

/// The card that Plex, Jellyfin and Kodi read next to a video.
fn nfo(job: &Job) -> String {
    let Job { probe, list, .. } = job;
    let date = probe.published.as_deref().unwrap_or_default();
    let author = escape(probe.author.as_deref().unwrap_or(&probe.site));
    let episode = list.as_ref().map(|list| list.place.to_string()).unwrap_or_else(|| date.get(5..).unwrap_or_default().replace('-', ""));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<episodedetails>\n  <title>{}</title>\n  <showtitle>{author}</showtitle>\n  <season>{}</season>\n  <episode>{episode}</episode>\n  <aired>{date}</aired>\n  <studio>{author}</studio>\n  <uniqueid type=\"{}\" default=\"true\">{}</uniqueid>\n</episodedetails>\n",
        escape(&probe.title),
        date.get(..4).unwrap_or("1"),
        escape(&probe.site.to_lowercase()),
        escape(&probe.id),
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn with(change: impl FnOnce(&mut Choice)) -> Choice {
        let mut choice = crate::choice::first(&Probe::light("https://a.com/1", "a"), &Settings::default());
        change(&mut choice);
        choice
    }

    #[test]
    fn a_file_that_needs_nothing_stays_as_it_is() {
        assert_eq!(recipe(&with(|_| {}), ".mp4", Some(10.0), None), None);
        // Silence only goes away from a sound: in a video, the picture would lose its place.
        assert_eq!(recipe(&with(|choice| choice.no_silence = true), ".mp4", Some(10.0), None), None);
    }

    #[test]
    fn the_same_volume_leaves_the_picture_alone() {
        let made = recipe(&with(|choice| choice.even = true), ".mkv", Some(10.0), None).unwrap();
        let options = made.options.join(" ");
        assert!(options.contains("-c copy") && options.contains("loudnorm") && options.contains("-c:a aac") && !options.contains("-vf"));
        assert_eq!(made.ending, ".mkv");
    }

    #[test]
    fn a_long_video_for_a_chat_gets_fewer_bits() {
        let rate = |seconds: f64| {
            let options = recipe(&with(|choice| choice.target = Target::Chat), ".webm", Some(seconds), None).unwrap().options;
            let at = options.iter().position(|one| one == "-b:v").unwrap();
            options[at + 1].trim_end_matches('k').parse::<u32>().unwrap()
        };
        assert_eq!((rate(10.0), rate(120.0), rate(4000.0)), (2500, 904, 120));
        // It also gets smaller, while the others keep their size. The ones that people send start to play before they arrive whole.
        let has = |target, what: &str| recipe(&with(|choice| choice.target = target), ".webm", Some(10.0), None).unwrap().options.join(" ").contains(what);
        let targets = [Target::Chat, Target::Anywhere, Target::Editing];
        assert_eq!(targets.map(|target| has(target, "min(1280,iw)")), [true, false, false]);
        assert_eq!(targets.map(|target| has(target, "+faststart")), [true, true, false]);
    }

    #[test]
    fn each_sound_has_its_encoder() {
        let encoders = [".mp3", ".opus", ".flac", ".wav", ".m4a"].map(|ending| sound_codec(ending)[0]);
        assert_eq!(encoders, ["libmp3lame", "libopus", "flac", "pcm_s16le", "aac"]);
    }

    /// A new folder, and in it a program that stands in for ffmpeg: it says that it has two seconds, and leaves the file that somebody asks for at the end.
    pub fn bench() -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let work = std::env::temp_dir().join(format!("ytdlp-finish-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&work).unwrap();
        let ffmpeg = work.join("ffmpeg");
        fs::write(&ffmpeg, "#!/bin/sh\necho out_time_us=2000000\nfor last; do :; done\necho made > \"$last\"\n").unwrap();
        fs::set_permissions(&ffmpeg, fs::Permissions::from_mode(0o755)).unwrap();
        (work, ffmpeg)
    }

    /// Runs a step on two clips and gives what the queue hears.
    fn heard(change: impl FnOnce(&mut Choice), step: fn(&Bench, &mut Parts) -> Result<(), Trouble>) -> Vec<Progress> {
        let (work, ffmpeg) = bench();
        let mut parts = Parts::new();
        for part in ["part-000000000-000004000", "part-000010000-000014000"] {
            let path = work.join(format!("{part}.mp4"));
            fs::write(&path, "video").unwrap();
            parts.insert(part.into(), vec![(path, ".mp4".into())]);
        }
        let job = Job::new(
            Probe::light("https://a.com/1", "a"),
            with(|choice| {
                choice.clips = vec![Clip { from: 0.0, to: 4.0 }, Clip { from: 10.0, to: 14.0 }];
                change(choice);
            }),
        );
        let said = std::sync::Mutex::new(vec![]);
        let links = Links { progress: &|progress| said.lock().unwrap().push(progress), started: &|_| true, log: &|_| {} };
        step(&Bench { job: &job, ffmpeg: &ffmpeg, settings: &Settings::default(), links: &links }, &mut parts).unwrap();
        fs::remove_dir_all(&work).unwrap();
        said.into_inner().unwrap()
    }

    #[test]
    fn the_queue_hears_what_happens_after_the_download() {
        let step = |step, part| Progress { step: Some(step), part, ..Default::default() };
        assert_eq!(heard(|choice| choice.join = true, join), [step(Step::Joining, None)]);
        assert_eq!(heard(|_| {}, join), []);
        // Two seconds of the four that each clip has, or all of them at double speed.
        let converting = |part| [None, Some(part), None, Some(part)].map(|part| step(Step::Converting, part));
        assert_eq!(heard(|choice| choice.even = true, convert), converting(0.5));
        assert_eq!(heard(|choice| choice.tempo = 2.0, convert), converting(1.0));
        // Joined, the two clips are one file of eight seconds.
        let both = heard(|choice| (choice.join, choice.even) = (true, true), |bench, parts| join(bench, parts).and_then(|()| convert(bench, parts)));
        assert_eq!(both, [step(Step::Joining, None), step(Step::Converting, None), step(Step::Converting, Some(0.25))]);
    }

    #[test]
    fn only_the_texts_that_you_want_stay() {
        let left = |change: &dyn Fn(&mut Choice)| {
            let work = std::env::temp_dir().join(format!("ytdlp-texts-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&work).unwrap();
            let words = |text: &str| format!("1\n00:00:01,000 --> 00:00:02,000\n{text}\n");
            let came = [
                (".mp4", "video".into()),
                (".en.srt", words("hello")),
                (".es.srt", words("hola")),
                (".info.json", r#"{"comments":[{"id":"1","parent":"root","author":"Ana","text":"Hi"}]}"#.into()),
                (".live_chat.json", String::new()),
                (".description", "about".into()),
            ];
            let files = came.map(|(ending, text): (&str, String)| {
                let path = work.join(format!("whole{ending}"));
                fs::write(&path, text).unwrap();
                (path, ending.to_string())
            });
            let mut parts = Parts::from([("whole".to_string(), files.to_vec())]);
            write_texts(&Job::new(Probe::light("https://a.com/1", "a"), with(change)), &mut parts).unwrap();
            let named: Vec<String> = parts["whole"].iter().map(|(_, ending)| ending.clone()).collect();
            let transcript = fs::read_to_string(work.join("whole.txt")).unwrap_or_default();
            // What goes to your folder is what there is.
            assert_eq!(fs::read_dir(&work).unwrap().count(), named.len());
            fs::remove_dir_all(&work).unwrap();
            (named.join(" "), transcript.trim().to_string())
        };
        let spanish = |place| Some(SubtitleChoice { languages: vec!["es".into(), "en".into()], place });
        // yt-dlp also leaves what the app needs for something else, and that goes away.
        assert_eq!(left(&|choice| choice.extras = vec![Extra::Lyrics]).0, ".mp4 .description.txt .lrc .chat.txt");
        assert_eq!(left(&|choice| choice.extras = vec![Extra::Comments]).0, ".mp4 .en.srt .es.srt .description.txt .comments.txt .chat.txt");
        let (files, text) = left(&|choice| (choice.extras, choice.subtitles) = (vec![Extra::Transcript, Extra::Info], spanish(Place::Inside)));
        assert_eq!((files.as_str(), text.as_str()), (".mp4 .info.json .description.txt .txt .chat.txt", "hola"));
        let (files, _) = left(&|choice| (choice.extras, choice.subtitles) = (vec![Extra::Transcript], spanish(Place::Beside)));
        assert_eq!(files, ".mp4 .en.srt .es.srt .description.txt .txt .chat.txt");
    }

    #[test]
    fn comments_and_chats_read_like_a_conversation() {
        let info = serde_json::json!({ "comments": [
            { "id": "1", "parent": "root", "author": "Ana", "text": "Hi\nall", "timestamp": 0, "like_count": 3 },
            { "id": "2", "parent": "1", "author": "Bo", "text": "Hi", "timestamp": 86400, "like_count": 0 } ] });
        assert_eq!(comments(&info), "Ana · 1970-01-01 · 3 likes\nHi\nall\n\n    Bo · 1970-01-02\n    Hi\n\n");
        let line = r#"{"replayChatItemAction":{"actions":[{"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{"message":{"runs":[{"text":"hello"}]},"authorName":{"simpleText":"Ana"},"timestampText":{"simpleText":"0:15"}}}}}]}}"#;
        assert_eq!(chat(line), "0:15 Ana: hello\n");
    }
}
