//! Tests the core with the real yt-dlp and ffmpeg, but without the network. They download a film that the test makes from
//! a local site. You need both programs: `cargo test -p ytdlp-core --test programs -- --ignored`.

mod desk;

use desk::{Desk, about, look, names, new_room, rooms};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use ytdlp_core::args::{self, Tools, Way};
use ytdlp_core::types::*;
use ytdlp_core::{choice, engine, files};

const MASTER: &str = r#"#EXTM3U
#EXT-X-VERSION:3
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="sound",NAME="English",DEFAULT=YES,LANGUAGE="en",URI="ven.m3u8"
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID="sound",NAME="Spanish",DEFAULT=NO,LANGUAGE="es",URI="ves.m3u8"
#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID="text",NAME="English",DEFAULT=NO,LANGUAGE="en",URI="text.m3u8"
#EXT-X-STREAM-INF:BANDWIDTH=3000000,RESOLUTION=1280x720,CODECS="avc1.42c01f,mp4a.40.2",AUDIO="sound",SUBTITLES="text"
vhd.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=900000,RESOLUTION=640x360,CODECS="avc1.42c01e,mp4a.40.2",AUDIO="sound",SUBTITLES="text"
vsd.m3u8
"#;

const TEXT: &str = "WEBVTT\n\n00:00:01.000 --> 00:00:04.000\nhello there\n\n00:00:11.000 --> 00:00:14.000\nand goodbye\n";

const PAGE: &str = r#"<html><head><title>The film</title><script type="application/ld+json">{"@context":"https://schema.org","@type":"VideoObject",
"name":"The film: part 1","description":"What it is about","uploadDate":"2026-03-04T10:00:00Z","duration":"PT20S","thumbnailUrl":"HOST/cover.jpg",
"contentUrl":"HOST/master.m3u8","author":{"@type":"Person","name":"Ana"},
"hasPart":[{"@type":"Clip","name":"Start","startOffset":0,"endOffset":10},{"@type":"Clip","name":"End","startOffset":10,"endOffset":20}]}</script></head></html>"#;

fn program(name: &str) -> String {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    let found = std::env::split_paths(&folders).chain([PathBuf::from("/opt/homebrew/bin")]).map(|folder| folder.join(name)).find(|path| path.exists());
    found.unwrap_or_else(|| panic!("{name} isn't in this computer")).to_string_lossy().into()
}

/// Makes the film: 20 seconds in two sizes, with two languages, two chapters, subtitles, and silence from 8 to 12.
fn shoot(folder: &Path) {
    let ffmpeg = |words: &[&str]| assert!(Command::new(program("ffmpeg")).current_dir(folder).args(["-y", "-v", "error"]).args(words).status().unwrap().success(), "{words:?}");
    let voice = |tone: u32| format!("aevalsrc=if(between(t\\,8\\,12)\\,0\\,0.2*sin({tone}*2*PI*t)):s=48000:d=20");
    #[rustfmt::skip]
    ffmpeg(&[
        "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=25:duration=20", "-f", "lavfi", "-i", &voice(440), "-f", "lavfi", "-i", &voice(880),
        "-filter_complex", "[0:v]split=2[a][b];[b]scale=640:360[s]", "-map", "[a]", "-map", "[s]", "-map", "1:a", "-map", "2:a",
        "-c:v", "libx264", "-preset", "ultrafast", "-crf", "34", "-g", "50", "-pix_fmt", "yuv420p", "-c:a", "aac",
        "-f", "hls", "-hls_time", "2", "-hls_playlist_type", "vod", "-hls_segment_filename", "v%v_%03d.ts", "-master_pl_name", "own.m3u8",
        "-var_stream_map", "v:0,agroup:s,name:hd v:1,agroup:s,name:sd a:0,agroup:s,name:en a:1,agroup:s,name:es", "v%v.m3u8",
    ]);
    ffmpeg(&["-f", "lavfi", "-i", "color=c=teal:size=640x360:duration=1", "-frames:v", "1", "cover.jpg"]);
    for (name, text) in [("master.m3u8", MASTER), ("film.html", PAGE), ("text.vtt", TEXT), ("text.m3u8", "#EXTM3U\n#EXT-X-TARGETDURATION:20\n#EXTINF:20.0,\ntext.vtt\n#EXT-X-ENDLIST\n")] {
        fs::write(folder.join(name), text).unwrap();
    }
}

/// The address of the film. The site runs until the tests end.
fn film() -> String {
    static HOST: OnceLock<String> = OnceLock::new();
    let host = HOST.get_or_init(|| {
        let folder = rooms().join("site");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        shoot(&folder);
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let host = format!("http://{}", server.server_addr());
        let own = host.clone();
        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                let name = request.url().trim_start_matches('/').to_string();
                let kind = match name.rsplit('.').next() {
                    Some("html") => "text/html",
                    Some("m3u8") => "application/vnd.apple.mpegurl",
                    Some("jpg") => "image/jpeg",
                    Some("vtt") => "text/vtt",
                    _ => "video/mp2t",
                };
                let _ = match fs::read(folder.join(&name)) {
                    Ok(body) => {
                        let body = if kind == "text/html" { String::from_utf8(body).unwrap().replace("HOST", &own).into_bytes() } else { body };
                        request.respond(tiny_http::Response::from_data(body).with_header(tiny_http::Header::from_bytes("Content-Type", kind).unwrap()))
                    }
                    Err(_) => request.respond(tiny_http::Response::empty(404)),
                };
            }
        });
        host
    });
    format!("{host}/film.html")
}

fn real() -> Desk {
    Desk::with(&program("yt-dlp"), &program("ffmpeg"), |settings| settings.height = Some(360))
}

/// Downloads the film with a choice, and returns its files.
fn save(desk: &Desk, change: impl FnOnce(&mut Choice)) -> Vec<String> {
    let id = desk.start_link(&film(), change);
    let done = desk.wait(&id, State::Done);
    desk.item(&id);
    done.files
}

fn near(real: f64, wanted: f64) {
    assert!((real - wanted).abs() < 0.35, "it lasts {real} and not {wanted}");
}

fn size(file: &str) -> (i64, i64) {
    let about = about(file);
    let picture = about["streams"].as_array().unwrap().iter().find(|one| one["width"].is_number()).unwrap();
    (picture["width"].as_i64().unwrap(), picture["height"].as_i64().unwrap())
}

fn clip(from: f64, to: f64) -> Clip {
    Clip { from, to }
}

#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn a_video_arrives_whole_with_its_data() {
    let desk = real();
    let ready = desk.core.read(&film(), false).unwrap();
    let probe = &ready.probe;
    assert_eq!((probe.title.as_str(), probe.author.as_deref(), probe.duration, probe.published.as_deref()), ("The film: part 1", Some("Ana"), Some(20.0), Some("2026-03-04")));
    assert_eq!((probe.chapters.len(), probe.pictures.len(), probe.sounds.len(), probe.subtitles.len()), (2, 2, 2, 1));
    let files = save(&desk, |choice| (choice.date, choice.tags.artist) = (FileDate::Published, "Mine: 100%".into()));
    assert_eq!(desk.out(), ["The film - part 1.mp4"]);
    let (streams, seconds) = look(&files[0]);
    assert!(streams.starts_with("h264 aac"), "{streams}");
    near(seconds, 20.0);
    assert_eq!(size(&files[0]), (640, 360));
    let about = about(&files[0]);
    assert_eq!((&about["format"]["tags"]["title"], &about["format"]["tags"]["artist"]), (&"The film: part 1".into(), &"Mine: 100%".into()));
    assert_eq!(about["chapters"].as_array().unwrap().len(), 2);
    let date = fs::metadata(&files[0]).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap();
    assert_eq!(files::day_of(date.as_secs_f64()), "2026-03-04");
    let cover = desk.core.library()[0].thumbnail.clone().unwrap();
    assert!(fs::metadata(cover).unwrap().len() > 100);
    assert_eq!(size(&save(&desk, |choice| choice.height = Some(720))[0]), (1280, 720));
}

#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn the_sound_comes_in_each_format_and_in_your_language() {
    let desk = real();
    let both = save(&desk, |choice| choice.languages = vec!["en".into(), "es".into()]);
    let (streams, _) = look(&both[0]);
    assert_eq!(streams.matches("aac").count(), 2, "{streams}");
    for (format, ending, codec) in [(SoundFormat::Mp3, "mp3", "mp3"), (SoundFormat::M4a, "m4a", "aac"), (SoundFormat::Opus, "opus", "opus"), (SoundFormat::Flac, "flac", "flac"), (SoundFormat::Wav, "wav", "pcm_s16le"), (SoundFormat::Original, "m4a", "aac")] {
        let files = save(&desk, |choice| (choice.take, choice.sound_format, choice.square_cover) = (Take::Sound, format, true));
        let (streams, seconds) = look(&files[0]);
        assert!(files.len() == 1 && files[0].ends_with(ending) && streams.starts_with(codec), "{files:?} {streams}");
        near(seconds, 20.0);
        if format == SoundFormat::Mp3 {
            assert_eq!(size(&files[0]), (360, 360), "the cover is square");
        }
    }
    let pair = save(&desk, |choice| (choice.take, choice.sound_format) = (Take::Both, SoundFormat::Mp3));
    assert!(pair.len() == 2 && look(&pair[0]).0.starts_with("h264 aac") && look(&pair[1]).0.starts_with("mp3"), "{pair:?}");
}

#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn clips_have_the_length_and_the_words_that_you_chose() {
    let desk = real();
    let beside = Some(SubtitleChoice { languages: vec!["en".into()], place: Place::Beside });
    let clips = save(&desk, |choice| (choice.clips, choice.exact, choice.subtitles) = (vec![clip(1.0, 5.0), clip(10.0, 16.0)], true, beside.clone()));
    assert_eq!(clips.len(), 4, "{clips:?}");
    let videos: Vec<&String> = clips.iter().filter(|file| file.ends_with(".mp4")).collect();
    near(look(videos[0]).1, 4.0);
    near(look(videos[1]).1, 6.0);
    let words = fs::read_to_string(clips.iter().filter(|file| file.ends_with(".srt")).nth(1).unwrap()).unwrap();
    assert!(words.contains("00:00:01,000 --> 00:00:04,000\nand goodbye") && !words.contains("hello"), "{words}");

    let joined = save(&desk, |choice| (choice.clips, choice.exact, choice.subtitles, choice.join) = (vec![clip(1.0, 5.0), clip(10.0, 16.0)], true, beside, true));
    assert_eq!(joined.len(), 2, "{joined:?}");
    near(look(&joined[0]).1, 10.0);
    let words = fs::read_to_string(&joined[1]).unwrap();
    assert!(words.contains("00:00:00,000 --> 00:00:03,000\nhello there") && words.contains("00:00:05,000 --> 00:00:08,000\nand goodbye"), "{words}");

    let inside = Some(SubtitleChoice { languages: vec!["en".into()], place: Place::Inside });
    let one = save(&desk, |choice| (choice.clips, choice.exact, choice.subtitles) = (vec![clip(10.0, 16.0)], true, inside));
    assert!(one.len() == 1 && look(&one[0]).0.contains("mov_text:eng"), "{one:?} {}", look(&one[0]).0);
    // Two chapters of ten seconds, each with its name.
    let chapters = save(&desk, |choice| choice.split = true);
    assert_eq!(chapters.len(), 2);
    assert!(chapters[0].contains("01 Start") && chapters[1].contains("02 End"), "{chapters:?}");
    near(look(&chapters[1]).1, 10.0);
}

#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn converts_for_the_place_where_it_goes() {
    let desk = real();
    let short = |choice: &mut Choice| (choice.clips, choice.exact) = (vec![clip(0.0, 2.0)], true);
    let made = |target, shape| {
        let files = save(&desk, |choice| {
            short(choice);
            (choice.target, choice.shape) = (target, shape);
        });
        assert_eq!(files.len(), 1, "{files:?}");
        let (streams, seconds) = look(&files[0]);
        near(seconds, 2.0);
        (Path::new(&files[0]).extension().unwrap().to_string_lossy().into_owned(), streams, size(&files[0]))
    };
    let expect = |target, shape, ending: &str, codecs: &str, wide: (i64, i64)| {
        let (real, streams, size) = made(target, shape);
        assert!(real == ending && streams.starts_with(codecs) && size == wide, "{target:?} {shape:?}: {real} {streams} {size:?}");
    };
    expect(Target::Anywhere, Shape::Original, "mp4", "h264 aac", (640, 360));
    expect(Target::Editing, Shape::Original, "mov", "prores pcm_s16le", (640, 360));
    expect(Target::Chat, Shape::Original, "mp4", "h264 aac", (640, 360));
    expect(Target::Gif, Shape::Original, "gif", "gif", (480, 270));
    expect(Target::None, Shape::Square, "mp4", "h264 aac", (360, 360));
    expect(Target::None, Shape::Vertical, "mp4", "h264 aac", (202, 360));
}

#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn changes_the_speed_the_volume_and_the_silences() {
    let desk = real();
    let fast = save(&desk, |choice| choice.tempo = 2.0);
    near(look(&fast[0]).1, 10.0);
    let even = save(&desk, |choice| (choice.take, choice.sound_format, choice.even) = (Take::Sound, SoundFormat::Mp3, true));
    let said = Command::new(program("ffmpeg")).args(["-hide_banner", "-i", &even[0], "-map", "0:a", "-af", "ebur128", "-f", "null", "-"]).output().unwrap();
    let said = String::from_utf8_lossy(&said.stderr).into_owned();
    let loud: f64 = said.rsplit_once("I:").unwrap().1.split_whitespace().next().unwrap().parse().unwrap();
    assert!((loud + 14.0).abs() < 2.0, "{loud} LUFS");
    let talk = save(&desk, |choice| (choice.take, choice.no_silence) = (Take::Sound, true));
    let seconds = look(&talk[0]).1;
    assert!((16.0..17.5).contains(&seconds), "four seconds of silence stay: {seconds}");
}

#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn the_text_comes_in_each_form() {
    let desk = real();
    let place = |place| Some(SubtitleChoice { languages: vec!["en".into()], place });
    let inside = save(&desk, |choice| choice.subtitles = place(Place::Inside));
    assert!(inside.len() == 1 && look(&inside[0]).0.contains("mov_text:eng"), "{inside:?}");
    let extras = save(&desk, |choice| {
        choice.name = Some("text".into());
        (choice.take, choice.extras) = (Take::Extras, vec![Extra::Description, Extra::Info, Extra::Cover, Extra::Transcript, Extra::Lyrics, Extra::Nfo]);
    });
    let folder = desk.room.join("out");
    assert_eq!(names(&folder).into_iter().filter(|name| name.starts_with("text")).collect::<Vec<_>>(), ["text.description.txt", "text.info.json", "text.jpg", "text.lrc", "text.nfo", "text.txt"], "{extras:?}");
    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!((read("text.description.txt").trim(), read("text.txt").as_str()), ("What it is about", "hello there\n\nand goodbye\n"));
    assert!(read("text.lrc").contains("[00:11.00]and goodbye") && read("text.nfo").contains("<aired>2026-03-04</aired>"));

    if engine::burns(Path::new(&program("ffmpeg"))) {
        let burned = save(&desk, |choice| choice.subtitles = place(Place::Burned));
        assert!(burned.len() == 1 && !look(&burned[0]).0.contains("mov_text"), "{burned:?}");
    } else {
        eprintln!("this ffmpeg can't draw subtitles, so nobody tried them");
    }
}

#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn a_pause_leaves_no_program_behind_and_goes_on_later() {
    let desk = Desk::with(&program("yt-dlp"), &program("ffmpeg"), |settings| settings.limit = Some(60_000));
    let id = desk.start_link(&film(), |choice| choice.height = Some(720));
    let work = desk.work(&id);
    desk::until("it has a part", || names(&work).iter().any(|name| name.contains(".part") || name.contains(".ytdl")).then_some(()));
    desk.core.pause(&id);
    let running = || {
        let list = Command::new("/bin/ps").args(["-axo", "command"]).output().unwrap();
        String::from_utf8_lossy(&list.stdout).lines().any(|line| line.contains(&*work.to_string_lossy()))
    };
    desk::until("its programs end", || (!running()).then_some(()));
    desk.core.save_settings(Settings { limit: None, ..desk.core.settings() });
    desk.core.resume(&id);
    let done = desk.wait(&id, State::Done);
    near(look(&done.files[0]).1, 20.0);
}

/// yt-dlp reads its options in order, so with `--version` at the end it fails if it doesn't know one of the others.
#[test]
#[ignore = "needs yt-dlp and ffmpeg"]
fn yt_dlp_knows_every_option_that_the_app_can_send() {
    let data = format!("{}/tests/data/sintel.json", env!("CARGO_MANIFEST_DIR"));
    let probe = ytdlp_core::probe::parse(&fs::read_to_string(data).unwrap(), "https://example.com").unwrap();
    let ytdlp = program("yt-dlp");
    let tools = Tools { ytdlp: ytdlp.clone().into(), deno: Some("/tmp/deno".into()), ffmpeg: Some("/tmp/ffmpeg".into()), gallery: None };
    let settings = Settings {
        proxy: Some("http://10.0.0.1:1".into()),
        ip: Ip::V4,
        netrc: true,
        plugins: Some("/tmp/plugins".into()),
        browser: Browser::Firefox,
        cookies_file: Some("/tmp/cookies.txt".into()),
        ..Default::default()
    };
    let way = Way { page: Some("https://example.com/page".into()), ..Default::default() };
    let all = |choice: &mut Choice| {
        choice.subtitles = Some(SubtitleChoice { languages: vec!["en".into()], place: Place::Inside });
        choice.extras = vec![Extra::Description, Extra::Comments, Extra::Chat, Extra::Cover, Extra::Info];
        choice.tags = Tags { title: "a: b".into(), artist: "-x".into(), album: "100%".into(), year: "2026".into(), genre: "\\".into() };
        (choice.mark, choice.cut) = (vec!["intro".into()], vec!["sponsor".into()]);
        (choice.container, choice.languages, choice.watched, choice.from_start) = (Container::Mkv, vec!["en".into(), "es".into()], true, true);
    };
    let sound = |choice: &mut Choice| (choice.take, choice.sound_format, choice.square_cover) = (Take::Sound, SoundFormat::Mp3, true);
    let clips = |choice: &mut Choice| (choice.clips, choice.exact) = (vec![clip(1.0, 2.5)], true);
    let split = |choice: &mut Choice| choice.split = true;
    let changes: [&dyn Fn(&mut Choice); 4] = [&all, &sound, &clips, &split];
    let mut calls = vec![args::to_read(&probe.url, Some(2), None, &tools, &settings, &way), args::to_read(&probe.url, None, Some(30), &tools, &Settings { ip: Ip::V6, ..settings.clone() }, &way)];
    for live in [Live::No, Live::Now, Live::Upcoming] {
        for change in changes {
            let probe = Probe { live, ..probe.clone() };
            let mut choice = choice::first(&probe, &settings);
            change(&mut choice);
            let plan = choice::plan(&probe, &choice);
            calls.push(args::to_run(&Job::new(probe, choice), &plan, &tools, &settings, &way, &new_room(), Some(1000)));
        }
    }
    for mut call in calls {
        let end = call.iter().position(|one| one == "--").unwrap();
        call.splice(end.., ["--version".to_string()]);
        let answer = Command::new(&ytdlp).args(&call).output().unwrap();
        assert!(answer.status.success(), "{}\n{call:?}", String::from_utf8_lossy(&answer.stderr));
    }
}
