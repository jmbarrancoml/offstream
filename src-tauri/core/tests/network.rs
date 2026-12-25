//! Downloads from the network, so it only runs with `cargo test -p ytdlp-core --test network -- --ignored`.
//! It downloads about 250 MB to temporary folders and deletes them. The second test needs ffprobe.

mod desk;

use desk::{look, new_room};
use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};
use ytdlp_core::engine::{Room, version_of};
use ytdlp_core::types::*;
use ytdlp_core::{Core, Nobody};

/// Downloads Sintel, by the Blender Foundation (CC BY), in five ways. It does them one at a time so YouTube doesn't block it.
#[test]
#[ignore = "downloads from YouTube"]
fn saves_a_real_video_in_five_ways() {
    let folder = new_room();
    let core = Core::open(folder.join("data"), Nobody).unwrap();
    core.save_settings(Settings { folder: folder.join("out").to_string_lossy().into(), browser: Browser::None, ..core.settings() });
    let ready = core.read("https://www.youtube.com/watch?v=eRsGyueVLvQ", false).unwrap();
    let save = |name: &str, change: &dyn Fn(&mut Choice)| -> Vec<String> {
        let mut choice = Choice { name: Some(name.into()), height: Some(240), ..ready.choice.clone() };
        change(&mut choice);
        core.start(ready.probe.clone(), choice, Origin::default());
        let start = Instant::now();
        loop {
            let job = core.jobs().pop().unwrap();
            if job.state == State::Done {
                eprintln!("{name}: {:.0} s", start.elapsed().as_secs_f64());
                return job.files;
            }
            assert!(start.elapsed() < Duration::from_secs(150), "{name}: {:?} {:?}", job.state, job.trouble);
            std::thread::sleep(Duration::from_millis(200));
        }
    };
    let subtitles = |place| Some(SubtitleChoice { languages: vec!["en".into(), "fi".into()], place });
    let near = |real: f64, wanted: f64| assert!((real - wanted).abs() < 1.0, "{real} instead of {wanted}");

    let both = save("both", &|choice| (choice.take, choice.sound_format, choice.subtitles) = (Take::Both, SoundFormat::Mp3, subtitles(Place::Inside)));
    assert_eq!(both.len(), 2, "{both:?}");
    let (streams, seconds) = look(&both[0]);
    assert!(streams.starts_with("h264 aac") && streams.contains(":eng") && streams.contains(":fin"), "{streams}");
    near(seconds, 888.0);
    assert!(look(&both[1]).0.starts_with("mp3"), "{both:?}");

    let clips = save("clips", &|choice| {
        choice.clips = vec![Clip { from: 110.0, to: 120.0 }, Clip { from: 200.0, to: 206.0 }];
        choice.subtitles = subtitles(Place::Beside);
        choice.exact = true;
    });
    let videos: Vec<&String> = clips.iter().filter(|file| file.ends_with(".mp4")).collect();
    assert_eq!((videos.len(), clips.len()), (2, 6), "{clips:?}");
    near(look(videos[0]).1, 10.0);
    near(look(videos[1]).1, 6.0);
    let lines = fs::read_to_string(clips.iter().find(|file| file.ends_with(".en.srt")).unwrap()).unwrap();
    assert!(lines.contains("00:00:0") && !lines.contains("00:01:5"), "{lines}");

    let inside = save("inside", &|choice| (choice.clips, choice.subtitles) = (vec![Clip { from: 110.0, to: 120.0 }], subtitles(Place::Inside)));
    let (streams, _) = look(&inside[0]);
    assert!(inside.len() == 1 && streams.contains("mov_text:eng") && streams.contains("mov_text:fin"), "{inside:?} {streams}");

    let sound = save("sound", &|choice| (choice.take, choice.clips) = (Take::Sound, vec![Clip { from: 30.0, to: 40.0 }]));
    let (streams, seconds) = look(&sound[0]);
    assert!(streams.starts_with("opus") || streams.starts_with("aac"), "{streams}");
    near(seconds, 10.0);

    let small = save("small", &|choice| (choice.prefer, choice.clips) = (Prefer::Small, vec![Clip { from: 30.0, to: 40.0 }]));
    assert!(look(&small[0]).0.starts_with("av1") || look(&small[0]).0.starts_with("vp9"), "{small:?}");

    assert_eq!(core.library().len(), 5);
    assert!(small.iter().all(|file| Path::new(file).exists()));
    core.close();
    fs::remove_dir_all(folder).unwrap();
}

#[test]
#[ignore = "downloads 150 MB"]
fn brings_checks_and_runs_the_real_programs() {
    let folder = new_room();
    let room = Room::apart(folder.clone());
    assert!(room.tools(&Settings::default()).is_none());
    let last = Cell::new(0.0);
    room.install(&Settings::default(), &|part| {
        assert!(part >= last.get(), "{part} after {}", last.get());
        last.set(part);
    })
    .unwrap();
    assert_eq!(last.get(), 1.0);
    let tools = room.tools(&Settings::default()).unwrap();
    assert_eq!(version_of(&tools.ytdlp), room.installed().ytdlp);
    assert!(version_of(&tools.deno.unwrap()).is_some());
    let ffmpeg = tools.ffmpeg.unwrap();
    assert!(ffmpeg.starts_with(&folder) && version_of(&ffmpeg).is_some());
    std::fs::remove_dir_all(folder).unwrap();
}
