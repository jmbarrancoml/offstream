//! Builds the arguments of yt-dlp. They go as a list and never through a shell, and the link goes after `--`,
//! so a link can't pass for an option.

use crate::types::*;
use std::path::{Path, PathBuf};

/// Where the programs are.
#[derive(Clone, Debug)]
pub struct Tools {
    pub ytdlp: PathBuf,
    pub deno: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    /// gallery-dl, for pages with photos. The app uses it if you have it.
    pub gallery: Option<PathBuf>,
}

/// What each progress line starts with, to tell it from the rest of what yt-dlp prints.
pub const PROGRESS: &str = "@progress ";
pub const POSTPROCESS: &str = "@process ";

fn push(args: &mut Vec<String>, items: &[&str]) {
    args.extend(items.iter().map(|item| item.to_string()));
}

fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// How to request a link: whether to use the proxy, the page it comes from, and the passwords, which never go in the arguments.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    /// The site said that the video isn't available in this country.
    pub blocked: bool,
    pub page: Option<String>,
    /// Configuration that yt-dlp reads from standard input. Other programs can see its arguments, but not this.
    pub secrets: Option<String>,
}

/// Writes the passwords in yt-dlp's configuration format.
pub fn secrets(account: Option<(&str, &str)>, video: Option<&str>) -> Option<String> {
    let quote = |text: &str| format!("'{}'", text.replace('\'', "'\"'\"'"));
    let account = account.map(|(user, password)| format!("--username {}\n--password {}\n", quote(user), quote(password)));
    let video = video.map(|password| format!("--video-password {}\n", quote(password)));
    let all = account.unwrap_or_default() + &video.unwrap_or_default();
    (!all.is_empty()).then_some(all)
}

fn proxy<'a>(url: &str, settings: &'a Settings, way: &Way) -> Option<&'a str> {
    let here = settings.proxy_sites.is_empty() || settings.proxy_sites.iter().any(|site| crate::links::is_at(url, site));
    settings.proxy.as_deref().filter(|proxy| !proxy.trim().is_empty() && here && (settings.proxy_use == ProxyUse::Always || way.blocked))
}

/// The arguments of every call: the programs, the session, and the option to ignore your own yt-dlp configuration.
fn common(url: &str, item: Option<u32>, tools: &Tools, settings: &Settings, way: &Way) -> Vec<String> {
    let mut args = vec![];
    if way.secrets.is_some() {
        push(&mut args, &["--config-locations", "-"]);
    }
    if let Some(proxy) = proxy(url, settings, way) {
        push(&mut args, &["--proxy", proxy]);
    }
    if let Some(page) = way.page.as_ref().filter(|page| crate::links::is_web(page)) {
        push(&mut args, &["--referer", page]);
    }
    match settings.ip {
        Ip::Any => {}
        Ip::V4 => push(&mut args, &["--force-ipv4"]),
        Ip::V6 => push(&mut args, &["--force-ipv6"]),
    }
    if settings.netrc {
        push(&mut args, &["--netrc"]);
    }
    if let Some(plugins) = &settings.plugins {
        push(&mut args, &["--plugin-dirs", plugins]);
    }
    if let Some(item) = item {
        push(&mut args, &["--playlist-items", &item.to_string()]);
    }
    push(&mut args, &["--ignore-config", "--no-playlist", "--no-colors", "--socket-timeout", "20"]);
    if let Some(deno) = &tools.deno {
        push(&mut args, &["--js-runtimes", &format!("deno:{}", path(deno))]);
    }
    if let Some(ffmpeg) = &tools.ffmpeg {
        push(&mut args, &["--ffmpeg-location", &path(ffmpeg)]);
    }
    if let Some(browser) = settings.browser.name() {
        push(&mut args, &["--cookies-from-browser", browser]);
    }
    if let Some(file) = &settings.cookies_file {
        push(&mut args, &["--cookies", file]);
    }
    args
}

/// The same for gallery-dl, which has other names for some things.
pub fn to_gallery(url: &str, settings: &Settings, way: &Way, more: &[&str]) -> Vec<String> {
    let mut args = vec![];
    push(&mut args, &["--config-ignore", "--no-colors", "--range", &format!("1-{}", crate::gallery::MOST)]);
    if let Some(proxy) = proxy(url, settings, way) {
        push(&mut args, &["--proxy", proxy]);
    }
    if let Some(browser) = settings.browser.name() {
        push(&mut args, &["--cookies-from-browser", browser]);
    }
    if let Some(file) = &settings.cookies_file {
        push(&mut args, &["--cookies", file]);
    }
    push(&mut args, more);
    push(&mut args, &["--", url]);
    args
}

/// `most` is how many videos to ask for in a list.
pub fn to_read(url: &str, item: Option<u32>, most: Option<usize>, tools: &Tools, settings: &Settings, way: &Way) -> Vec<String> {
    let mut args = common(url, item, tools, settings, way);
    push(&mut args, &["-J", "--flat-playlist", "--ignore-no-formats-error"]);
    if let (Some(most), None) = (most, item) {
        push(&mut args, &["--playlist-end", &most.to_string()]);
    }
    push(&mut args, &["--", url]);
    args
}

/// The arguments that say what to download. The app and the command you copy share them.
fn essence(probe: &Probe, choice: &Choice, plan: &Plan) -> Vec<String> {
    let mut args = vec![];
    let only_sound = choice.take == Take::Sound || (plan.picture.is_none() && !probe.sounds.is_empty());
    if choice.take == Take::Extras {
        push(&mut args, &["--skip-download"]);
        extras(&mut args, probe, choice);
        return with_own(args, choice);
    }
    push(&mut args, &["-f", &formats(choice, plan, only_sound)]);
    if only_sound {
        sound(&mut args, probe, choice);
    } else {
        push(&mut args, &["--merge-output-format", &plan.ext]);
        if choice.container != Container::Auto {
            push(&mut args, &["--remux-video", &plan.ext]);
        }
        if plan.sounds.len() > 1 {
            push(&mut args, &["--audio-multistreams"]);
        }
    }
    extras(&mut args, probe, choice);
    push(&mut args, &["--embed-metadata"]);
    tags(&mut args, &choice.tags);
    for clip in &choice.clips {
        push(&mut args, &["--download-sections", &format!("*{}-{}", clip.from, clip.to)]);
    }
    if !choice.clips.is_empty() && choice.exact {
        push(&mut args, &["--force-keyframes-at-cuts"]);
    }
    if choice.split && choice.clips.is_empty() {
        push(&mut args, &["--split-chapters"]);
    }
    for (option, kinds) in [("--sponsorblock-mark", &choice.mark), ("--sponsorblock-remove", &choice.cut)] {
        if !kinds.is_empty() {
            push(&mut args, &[option, &kinds.join(",")]);
        }
    }
    match probe.live {
        Live::Now if choice.from_start => push(&mut args, &["--live-from-start"]),
        Live::Upcoming => push(&mut args, &["--wait-for-video", "30-120"]),
        _ => {}
    }
    if choice.watched {
        push(&mut args, &["--mark-watched"]);
    }
    with_own(args, choice)
}

/// Adds the options that you wrote. A lone `--` would turn the ones after it into links.
fn with_own(mut args: Vec<String>, choice: &Choice) -> Vec<String> {
    args.extend(choice.args.iter().filter(|one| *one != "--").cloned());
    args
}

/// Writes your tags over the ones of the site.
fn tags(args: &mut Vec<String>, tags: &Tags) {
    for (name, value) in [("title", &tags.title), ("artist", &tags.artist), ("album", &tags.album), ("date", &tags.year), ("genre", &tags.genre)] {
        let value = value.trim();
        if !value.is_empty() {
            // yt-dlp takes a single word for the name of a field. The empty field at the end makes it a text.
            let text = value.replace('\\', "\\\\").replace('%', "%%").replace(':', "\\:");
            push(args, &["--parse-metadata", &format!("{text}%(nothing|)s:%(meta_{name})s")]);
        }
    }
}

/// The files that come with the video. `finish.rs` turns them into something to read.
fn extras(args: &mut Vec<String>, probe: &Probe, choice: &Choice) {
    let wants = |one: Extra| choice.extras.contains(&one);
    if wants(Extra::Description) {
        push(args, &["--write-description"]);
    }
    if wants(Extra::Comments) {
        push(args, &["--write-comments"]);
    }
    if wants(Extra::Comments) || wants(Extra::Info) {
        push(args, &["--write-info-json"]);
    }
    if wants(Extra::Cover) || wants(Extra::Nfo) {
        push(args, &["--write-thumbnail", "--convert-thumbnails", "jpg"]);
    }
    subtitles(args, probe, choice);
}

/// The subtitle languages to download: the ones you chose, plus the one that the transcript comes from if you want it.
fn subtitle_languages(probe: &Probe, choice: &Choice) -> Vec<String> {
    let mut languages = choice.subtitles.as_ref().map(|chosen| chosen.languages.clone()).unwrap_or_default();
    let reads = choice.extras.iter().any(|one| matches!(one, Extra::Transcript | Extra::Lyrics));
    if reads && languages.is_empty() {
        languages.extend(spoken_subtitle(probe));
    }
    languages
}

/// The subtitles in the video's own language. Written ones go before automatic ones.
pub fn spoken_subtitle(probe: &Probe) -> Option<String> {
    let base = |code: &str| code.split('-').next().unwrap_or_default().to_string();
    let spoken = probe.sounds.iter().find(|one| one.original).and_then(|one| one.language.as_deref()).map(base);
    let same = |one: &&Subtitle| spoken.as_ref().is_none_or(|spoken| base(&one.language) == *spoken);
    let find = |automatic: bool| probe.subtitles.iter().filter(|one| one.automatic == automatic).find(same);
    // "en-orig" is the one that YouTube heard, and the others are its translations.
    let heard = probe.subtitles.iter().find(|one| one.language.ends_with("-orig"));
    find(false).or(heard).or_else(|| find(true)).or(probe.subtitles.first()).map(|one| one.language.clone())
}

fn formats(choice: &Choice, plan: &Plan, only_sound: bool) -> String {
    let ids: Vec<&str> = plan.picture.iter().map(|one| one.format.as_str()).chain(plan.sounds.iter().map(|one| one.format.as_str())).collect();
    let height = plan.picture.as_ref().map(|one| one.height).or(choice.height).filter(|height| *height > 0);
    // Sites rename their formats from one minute to the next. If these are gone, take the closest.
    let closest = match (!only_sound, height) {
        (false, _) => "ba/b".into(),
        (true, Some(height)) => format!("bv*[height<={height}]+ba/b[height<={height}]/bv*+ba/b"),
        (true, None) => "bv*+ba/b".into(),
    };
    match ids.join("+") {
        ids if ids.is_empty() => closest,
        // You chose this exact format, so there's no fallback.
        ids if choice.format.is_some() => ids,
        ids => format!("{ids}/{closest}"),
    }
}

fn sound(args: &mut Vec<String>, probe: &Probe, choice: &Choice) {
    push(args, &["-x"]);
    let (format, quality) = match choice.sound_format {
        SoundFormat::Original => ("best", None),
        SoundFormat::Mp3 => ("mp3", Some("0")),
        SoundFormat::M4a => ("m4a", Some("192K")),
        SoundFormat::Opus => ("opus", Some("160K")),
        SoundFormat::Flac => ("flac", None),
        SoundFormat::Wav => ("wav", None),
    };
    push(args, &["--audio-format", format]);
    if let Some(quality) = quality {
        push(args, &["--audio-quality", quality]);
    }
    if probe.thumbnail.is_some() && choice.sound_format != SoundFormat::Wav {
        if choice.square_cover {
            // A PNG, because yt-dlp skips the conversion, and the crop with it, when the cover is already a JPEG.
            push(args, &["--embed-thumbnail", "--convert-thumbnails", "png", "--ppa", "ThumbnailsConvertor+ffmpeg_o:-vf crop=\"'min(iw,ih)':'min(iw,ih)'\""]);
        } else {
            push(args, &["--embed-thumbnail", "--convert-thumbnails", "jpg"]);
        }
    }
}

fn subtitles(args: &mut Vec<String>, probe: &Probe, choice: &Choice) {
    let mut languages = subtitle_languages(probe, choice);
    if choice.take == Take::Sound && !choice.extras.iter().any(|one| matches!(one, Extra::Transcript | Extra::Lyrics)) {
        languages.clear();
    }
    let chat = choice.extras.contains(&Extra::Chat);
    if languages.is_empty() && !chat {
        return;
    }
    let automatic = |language: &String| probe.subtitles.iter().any(|one| one.language == *language && one.automatic);
    let some_automatic = languages.iter().any(automatic);
    if chat || !languages.iter().all(automatic) {
        push(args, &["--write-subs"]);
    }
    if some_automatic {
        push(args, &["--write-auto-subs"]);
    }
    let texts = !languages.is_empty();
    if chat {
        languages.push("live_chat".into());
    }
    push(args, &["--sub-langs", &languages.join(",")]);
    if texts {
        push(args, &["--convert-subs", "srt"]);
    }
    // A clip's subtitles have to be cut first. The app embeds them afterwards.
    let inside = choice.subtitles.as_ref().is_some_and(|chosen| chosen.place == Place::Inside && !chosen.languages.is_empty());
    if inside && choice.clips.is_empty() && matches!(choice.take, Take::Video | Take::Both) {
        push(args, &["--embed-subs"]);
        if choice.extras.is_empty() {
            // Otherwise yt-dlp also keeps the separate subtitle files.
            push(args, &["--compat-options", "no-keep-subs"]);
        }
    }
}

/// The command for a terminal, with nothing in it that only the app needs.
pub fn to_copy(probe: &Probe, choice: &Choice, plan: &Plan) -> Vec<String> {
    if probe.photos.is_some() {
        return ["gallery-dl", "-D", &choice.folder, "--", &probe.url].map(String::from).to_vec();
    }
    let mut args = vec!["yt-dlp".into()];
    args.extend(essence(probe, choice, plan));
    let name = crate::files::clean(choice.name.as_deref().unwrap_or(&probe.title)).replace('%', "%%");
    let section = if choice.clips.is_empty() { "" } else { " %(section_start)s-%(section_end)s" };
    push(&mut args, &["-o", &format!("{}/{name}{section}.%(ext)s", choice.folder), "--", &probe.url]);
    args
}

/// The command that the app runs. It downloads to `work`, and the app moves the files when they're finished.
pub fn to_run(job: &Job, plan: &Plan, tools: &Tools, settings: &Settings, way: &Way, work: &Path, limit: Option<u64>) -> Vec<String> {
    let Job { probe, choice, .. } = job;
    let mut args = common(&probe.url, probe.item, tools, settings, way);
    args.extend(essence(probe, choice, plan));
    // yt-dlp doesn't number the clips, so each one carries its times, in milliseconds. `runner::clip_of` reads them.
    let output = if choice.clips.is_empty() { "whole.%(ext)s" } else { "part-%(section_start*1000)09d-%(section_end*1000)09d.%(ext)s" };
    push(&mut args, &["-o", "chapter:chapter-%(section_number)03d.%(ext)s"]);
    push(&mut args, &["-P", &path(work), "-o", output, "--no-mtime", "--continue", "--newline", "--progress", "--progress-delta", "0.25"]);
    push(&mut args, &["--retries", "10", "--fragment-retries", "10", "--retry-sleep", "exp=1:20", "--concurrent-fragments", "4"]);
    let progress = "%(info.vcodec)s|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s";
    push(&mut args, &["--progress-template", &format!("download:{PROGRESS}{progress}")]);
    push(&mut args, &["--progress-template", &format!("postprocess:{POSTPROCESS}%(progress.postprocessor)s")]);
    if let Some(limit) = limit {
        push(&mut args, &["--limit-rate", &limit.to_string()]);
    }
    push(&mut args, &["--", &probe.url]);
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::choice;

    fn read(name: &str) -> Probe {
        let file = format!("{}/tests/data/{name}.json", env!("CARGO_MANIFEST_DIR"));
        crate::probe::parse(&std::fs::read_to_string(file).unwrap(), "https://example.com").unwrap()
    }

    fn command(probe: &Probe, change: impl FnOnce(&mut Choice)) -> Vec<String> {
        let mut choice = choice::first(probe, &Settings::default());
        change(&mut choice);
        to_copy(probe, &choice, &choice::plan(probe, &choice))
    }

    /// The value that follows an option.
    fn after<'a>(args: &'a [String], option: &str) -> Option<&'a str> {
        args.iter().position(|one| one == option).map(|at| args[at + 1].as_str())
    }

    fn bare() -> Tools {
        Tools { ytdlp: "yt-dlp".into(), deno: None, ffmpeg: None, gallery: None }
    }

    #[test]
    fn a_link_never_passes_for_an_option() {
        let args = to_read("--exec=rm", None, None, &bare(), &Settings::default(), &Way::default());
        assert_eq!(args[args.len() - 2..], ["--", "--exec=rm"]);
        let probe = Probe { url: "--exec=rm".into(), ..read("bbb") };
        let args = command(&probe, |_| {});
        assert_eq!(args[args.len() - 2..], ["--", "--exec=rm"]);
    }

    #[test]
    fn a_password_never_reaches_the_arguments() {
        let way = Way { secrets: secrets(Some(("me", "it's")), Some("open sesame")), ..Default::default() };
        assert_eq!(way.secrets.as_deref(), Some("--username 'me'\n--password 'it'\"'\"'s'\n--video-password 'open sesame'\n"));
        let args = to_read("https://a.com/1", None, None, &bare(),&Settings::default(), &way).join(" ");
        assert!(args.contains("--config-locations -") && !args.contains("sesame"));
    }

    #[test]
    fn the_proxy_goes_where_and_when_you_said() {
        let settings = Settings { proxy: Some("socks5://localhost:9050".into()), proxy_use: ProxyUse::Blocked, proxy_sites: vec!["bbc.co.uk".into()], ..Default::default() };
        let used = |url: &str, blocked: bool| proxy(url, &settings, &Way { blocked, ..Default::default() }).is_some();
        assert_eq!([used("https://www.bbc.co.uk/a", true), used("https://www.bbc.co.uk/a", false), used("https://youtube.com/a", true)], [true, false, false]);
    }

    #[test]
    fn tags_and_extras_become_options() {
        let probe = read("sintel");
        let args = command(&probe, |choice| {
            choice.tags = Tags { artist: "Queen".into(), album: "Live: 100%".into(), ..Default::default() };
            choice.extras = vec![Extra::Comments, Extra::Transcript];
            (choice.mark, choice.cut) = (vec!["intro".into()], vec!["sponsor".into(), "selfpromo".into()]);
            choice.args = vec!["--".into(), "--geo-bypass".into()];
        });
        assert!(args.contains(&"Queen%(nothing|)s:%(meta_artist)s".into()) && args.contains(&"Live\\: 100%%%(nothing|)s:%(meta_album)s".into()));
        assert!(args.contains(&"--write-comments".into()));
        // The transcript comes from the written subtitles in the film's language.
        assert_eq!(after(&args, "--sub-langs"), Some("en"));
        assert_eq!((after(&args, "--sponsorblock-mark"), after(&args, "--sponsorblock-remove")), (Some("intro"), Some("sponsor,selfpromo")));
        assert_eq!(args.iter().filter(|one| *one == "--").count(), 1);
    }

    #[test]
    fn one_that_nobody_read_still_has_a_command() {
        let light = Probe::light("https://a.com/1", "a");
        assert_eq!(after(&command(&light, |choice| choice.height = Some(720)), "-f"), Some("bv*[height<=720]+ba/b[height<=720]/bv*+ba/b"));
        assert_eq!(after(&command(&light, |choice| choice.take = Take::Sound), "-f"), Some("ba/b"));
    }

    #[test]
    fn takes_the_planned_formats_and_falls_back() {
        let args = command(&read("bbb"), |_| {});
        assert_eq!(after(&args, "-f"), Some("299+140/bv*[height<=1080]+ba/b[height<=1080]/bv*+ba/b"));
        let args = command(&read("bbb"), |choice| choice.format = Some("401".into()));
        assert_eq!(after(&args, "-f"), Some("401+140"));
    }

    #[test]
    fn sound_becomes_the_format_you_chose() {
        let args = command(&read("bbb"), |choice| (choice.take, choice.sound_format) = (Take::Sound, SoundFormat::Mp3));
        assert!(args.contains(&"-x".into()) && args.contains(&"--embed-thumbnail".into()));
        assert_eq!(after(&args, "--audio-format"), Some("mp3"));
        assert!(!args.contains(&"--merge-output-format".into()));
        // A WAV has no place for a cover.
        assert!(!command(&read("bbb"), |choice| (choice.take, choice.sound_format) = (Take::Sound, SoundFormat::Wav)).contains(&"--embed-thumbnail".into()));
    }

    #[test]
    fn asks_for_written_or_automatic_subtitles_as_needed() {
        let inside = |languages: &[&str]| Some(SubtitleChoice { languages: languages.iter().map(|one| one.to_string()).collect(), place: Place::Inside });
        let written = command(&read("sintel"), |choice| choice.subtitles = inside(&["en"]));
        assert!(written.contains(&"--write-subs".into()) && !written.contains(&"--write-auto-subs".into()));
        assert!(written.contains(&"--embed-subs".into()));
        assert_eq!(after(&written, "--compat-options"), Some("no-keep-subs"));
        let automatic = command(&read("bbb"), |choice| choice.subtitles = inside(&["ca"]));
        assert!(automatic.contains(&"--write-auto-subs".into()) && !automatic.contains(&"--write-subs".into()));
        let clip = command(&read("sintel"), |choice| {
            choice.subtitles = inside(&["en"]);
            choice.clips = vec![Clip { from: 10.0, to: 20.0 }];
        });
        assert!(!clip.contains(&"--embed-subs".into()));
    }

    #[test]
    fn several_languages_go_in_one_file() {
        let mut probe = read("bbb");
        let dubbed = Sound { format: "140-1".into(), language: Some("es".into()), original: false, ..probe.sounds.iter().find(|one| one.format == "140").unwrap().clone() };
        probe.sounds.push(dubbed);
        let original = probe.sounds[0].language.clone().unwrap();
        let args = command(&probe, |choice| choice.languages = vec![original, "es".into()]);
        assert!(after(&args, "-f").unwrap().starts_with("299+140+140-1/"));
        assert!(args.contains(&"--audio-multistreams".into()));
    }

    #[test]
    fn the_limit_and_the_session_reach_yt_dlp() {
        let probe = read("bbb");
        let settings = Settings { browser: Browser::Firefox, cookies_file: Some("/tmp/cookies.txt".into()), ..Default::default() };
        let choice = choice::first(&probe, &settings);
        let plan = choice::plan(&probe, &choice);
        let job = Job::new(probe, choice);
        let tools = Tools { deno: Some("/opt/deno".into()), ffmpeg: Some("/opt/ffmpeg".into()), ..bare() };
        let args = to_run(&job, &plan, &tools, &settings, &Way::default(), Path::new("/tmp/work"), Some(500_000));
        for (option, value) in [("--limit-rate", "500000"), ("--cookies-from-browser", "firefox"), ("--cookies", "/tmp/cookies.txt"), ("--js-runtimes", "deno:/opt/deno"), ("--ffmpeg-location", "/opt/ffmpeg"), ("-P", "/tmp/work")] {
            assert_eq!(after(&args, option), Some(value), "{option}");
        }
        // The command you copy says nothing about your session or your folders.
        assert!(!to_copy(&job.probe, &job.choice, &plan).iter().any(|one| one.contains("cookies")));
    }

    #[test]
    fn a_percent_sign_in_a_title_is_not_a_template() {
        let probe = Probe { title: "100% real".into(), ..read("bbb") };
        assert!(after(&command(&probe, |_| {}), "-o").unwrap().ends_with("/100%% real.%(ext)s"));
    }

    #[test]
    fn clips_say_where_to_cut() {
        let args = command(&read("bbb"), |choice| {
            choice.clips = vec![Clip { from: 75.0, to: 90.5 }];
            choice.exact = true;
        });
        assert_eq!(after(&args, "--download-sections"), Some("*75-90.5"));
        assert!(args.contains(&"--force-keyframes-at-cuts".into()));
        // The exact cut takes long, because it converts again. The chapters of a clip would be loose pieces.
        let fast = command(&read("bbb"), |choice| (choice.clips, choice.exact, choice.split) = (vec![Clip { from: 75.0, to: 90.5 }], false, true));
        let whole = command(&read("bbb"), |choice| (choice.exact, choice.split) = (true, true));
        let has = |args: &[String]| ["--force-keyframes-at-cuts", "--split-chapters"].map(|option| args.contains(&option.into()));
        assert_eq!([has(&fast), has(&whole)], [[false, false], [false, true]]);
    }

    #[test]
    fn each_file_that_comes_with_the_video_has_its_option() {
        use Extra::*;
        let options = ["--write-description", "--write-comments", "--write-info-json", "--write-thumbnail", "--write-subs", "--convert-subs"];
        for (extra, wanted) in [
            (Description, vec!["--write-description"]),
            (Comments, vec!["--write-comments", "--write-info-json"]),
            (Info, vec!["--write-info-json"]),
            (Cover, vec!["--write-thumbnail"]),
            (Nfo, vec!["--write-thumbnail"]),
            // The chat isn't a text with times that turns into SRT.
            (Chat, vec!["--write-subs"]),
            (Transcript, vec!["--write-subs", "--convert-subs"]),
            (Lyrics, vec!["--write-subs", "--convert-subs"]),
        ] {
            for take in [Take::Video, Take::Sound, Take::Extras] {
                let args = command(&read("sintel"), |choice| (choice.take, choice.extras) = (take, vec![extra]));
                let sent: Vec<_> = options.into_iter().filter(|option| args.contains(&option.to_string())).collect();
                assert_eq!(sent, wanted, "{extra:?} of {take:?}");
                assert_eq!(args.contains(&"--skip-download".into()), take == Take::Extras);
            }
        }
    }

    #[test]
    fn the_text_comes_from_what_people_say_in_the_video() {
        let subtitle = |language: &str, automatic: bool| Subtitle { language: language.into(), name: String::new(), automatic };
        let spoken = |language: Option<&str>, subtitles: Vec<Subtitle>| {
            let sound = Sound { language: language.map(String::from), original: true, ..read("bbb").sounds[0].clone() };
            spoken_subtitle(&Probe { sounds: vec![sound], subtitles, ..Probe::light("https://a.com/1", "a") })
        };
        assert_eq!(spoken(Some("es-419"), vec![subtitle("en", false), subtitle("es", false), subtitle("es-orig", true)]).as_deref(), Some("es"));
        assert_eq!(spoken(Some("es"), vec![subtitle("en", false), subtitle("ca", true), subtitle("es-orig", true)]).as_deref(), Some("es-orig"));
        assert_eq!(spoken(Some("es"), vec![subtitle("en", false), subtitle("es", true)]).as_deref(), Some("es"));
        assert_eq!(spoken(Some("es"), vec![subtitle("en", false)]).as_deref(), Some("en"));
        assert_eq!(spoken(None, vec![subtitle("ca", true), subtitle("en", false)]).as_deref(), Some("en"));
        assert_eq!(spoken(None, vec![]), None);
    }

    #[test]
    fn a_live_video_comes_from_its_start_or_waits_for_it() {
        let live = |live: Live, from_start: bool| command(&Probe { live, ..read("bbb") }, |choice| choice.from_start = from_start);
        let start = "--live-from-start".to_string();
        assert_eq!([(Live::Now, true), (Live::Now, false), (Live::No, true)].map(|(now, from)| live(now, from).contains(&start)), [true, false, false]);
        assert_eq!(after(&live(Live::Upcoming, false), "--wait-for-video"), Some("30-120"));
    }
}
