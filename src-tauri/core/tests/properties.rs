//! Rules that hold for any text, number or choice. The computer makes up hundreds of cases for each one.

use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use std::path::Path;
use ytdlp_core::args::{self, Tools, Way};
use ytdlp_core::srt::{self, Line};
use ytdlp_core::types::*;
use ytdlp_core::{choice, files, links, lists, probe};

/// The words that a shell would read, as yt-dlp does with its configuration.
fn shell(text: &str) -> Vec<String> {
    let (mut words, mut word, mut quote, mut open) = (vec![], String::new(), None, false);
    for char in text.chars() {
        match (quote, char) {
            (Some(mark), char) if mark == char => quote = None,
            (Some(_), char) => word.push(char),
            (None, '\'' | '"') => (quote, open) = (Some(char), true),
            (None, char) if char.is_whitespace() => {
                if open || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                open = false;
            }
            (None, char) => word.push(char),
        }
    }
    words
}

fn sintel() -> Probe {
    let path = format!("{}/tests/data/sintel.json", env!("CARGO_MANIFEST_DIR"));
    probe::parse(&std::fs::read_to_string(path).unwrap(), "https://example.com").unwrap()
}

fn text(name: Option<String>, template: Option<String>) -> Choice {
    Choice { name, template, ..choice::first(&Probe::light("https://a.com", "a"), &Settings::default()) }
}

fn any_choice() -> impl Strategy<Value = Choice> {
    let take = prop_oneof![Just(Take::Video), Just(Take::Sound), Just(Take::Both)];
    let prefer = prop_oneof![Just(Prefer::Compatible), Just(Prefer::Quality), Just(Prefer::Small)];
    let container = prop_oneof![Just(Container::Auto), Just(Container::Mp4), Just(Container::Mkv), Just(Container::Webm)];
    let sound = prop_oneof![Just(SoundFormat::Original), Just(SoundFormat::Mp3), Just(SoundFormat::M4a), Just(SoundFormat::Opus), Just(SoundFormat::Flac), Just(SoundFormat::Wav)];
    let clips = prop::collection::vec((0.0..800.0f64, 0.5..60.0f64).prop_map(|(from, long)| Clip { from, to: from + long }), 0..4);
    (take, prefer, container, sound, prop::option::of(1u32..5000), clips, prop::collection::vec(".{0,12}", 0..3), any::<bool>()).prop_map(|(take, prefer, container, sound_format, height, clips, args, exact)| Choice {
        take,
        prefer,
        container,
        sound_format,
        height,
        clips,
        args,
        exact,
        ..text(None, None)
    })
}

proptest! {
    // A case that fails stays in `properties.regressions`, and the next runs start with it.
    #![proptest_config(ProptestConfig { failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("regressions"))), ..Default::default() })]

    #[test]
    fn a_clean_name_is_one_file_in_its_folder(name in "\\PC{0,300}|[./\\\\: \n\t?*<>|\"]{0,40}") {
        let clean = files::clean(&name);
        prop_assert!(!clean.is_empty() && clean.len() <= 200);
        prop_assert!(!clean.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\n', '\0']));
        prop_assert!(!clean.starts_with(['.', ' ']) && !clean.ends_with(['.', ' ']), "{clean:?}");
        let file = Path::new("/out").join(&clean);
        prop_assert_eq!(file.parent(), Some(Path::new("/out")));
        prop_assert_eq!(files::clean(&clean), clean);
    }

    #[test]
    fn a_template_leaves_no_braces_of_its_own(title in "[a-zA-Z0-9 ]{1,30}", template in "(\\{(title|author|date|year|quality|site|id|list|number)\\}|[-_ ()\\[\\]a-z]){1,8}") {
        let job = Job::new(Probe { title, ..Probe::light("https://a.com/1", "") }, text(None, Some(template)));
        let name = files::name_for(&job, "720p");
        prop_assert!(!name.is_empty() && !name.contains(['{', '}']), "{name}");
    }

    #[test]
    fn a_password_arrives_as_you_wrote_it(user in "\\PC{1,20}", password in "\\PC{1,40}", video in "\\PC{1,40}") {
        let config = args::secrets(Some((&user, &password)), Some(&video)).unwrap();
        prop_assert_eq!(shell(&config), ["--username", &user, "--password", &password, "--video-password", &video]);
    }

    #[test]
    fn no_choice_can_add_a_link_or_lose_the_folder(choice in any_choice()) {
        let probe = sintel();
        let tools = Tools { ytdlp: "yt-dlp".into(), deno: None, ffmpeg: None, gallery: None };
        let plan = choice::plan(&probe, &choice);
        let call = args::to_run(&Job::new(probe.clone(), choice.clone()), &plan, &tools, &Settings::default(), &Way::default(), Path::new("/work"), None);
        // One link, at the end, and what goes before it are options.
        prop_assert_eq!(call.iter().filter(|one| *one == "--").count(), 1);
        prop_assert_eq!(&call[call.len() - 2..], ["--".to_string(), probe.url.clone()]);
        let folder = call.iter().rposition(|one| one == "-P").unwrap();
        prop_assert_eq!(&call[folder + 1], "/work");
        prop_assert_eq!(call.iter().filter(|one| *one == "--download-sections").count(), choice.clips.len());
        // A video never comes silent when the site has sounds.
        if choice.take != Take::Sound {
            prop_assert!(plan.picture.as_ref().is_some_and(|picture| picture.has_sound) || !plan.sounds.is_empty());
        }
        if let (Some(most), Some(picture)) = (choice.height, &plan.picture) {
            let smallest = plan.qualities.iter().map(|one| one.height).min().unwrap_or(0);
            prop_assert!(picture.height <= most.max(smallest), "{} for {most}", picture.height);
        }
    }

    #[test]
    fn subtitles_survive_a_round_trip(times in prop::collection::vec((0u32..5_000_000, 1u32..9000, "[a-z]{1,9}( [a-z]{1,9}){0,3}"), 0..12)) {
        let lines: Vec<Line> = times.into_iter().map(|(from, long, words)| Line { from: f64::from(from) / 1000.0, to: f64::from(from + long) / 1000.0, words }).collect();
        let back = srt::lines(&srt::write(&lines));
        prop_assert_eq!(back.len(), lines.len());
        for (a, b) in back.iter().zip(&lines) {
            prop_assert!((a.from - b.from).abs() < 0.001 && (a.to - b.to).abs() < 0.001 && a.words == b.words);
        }
    }

    #[test]
    fn the_words_of_a_clip_stay_inside_it(from in 0.0..50.0f64, long in 0.1..50.0f64, starts in prop::collection::vec((0.0..100.0f64, 0.1..9.0f64), 0..12)) {
        let all: Vec<Line> = starts.iter().map(|(from, long)| Line { from: *from, to: from + long, words: "a".into() }).collect();
        for line in srt::lines(&srt::cut(&srt::write(&all), Clip { from, to: from + long })) {
            prop_assert!(line.from >= 0.0 && line.from <= line.to && line.to <= long + 0.001, "{line:?} in {long}");
        }
    }

    #[test]
    fn a_day_gives_the_same_day_back(days in 0u32..40_000) {
        let day = files::day_of(f64::from(days) * 86_400.0);
        let folder = std::env::temp_dir().join(format!("ytdlp-day-{}-{days}", std::process::id()));
        std::fs::write(&folder, "").unwrap();
        files::set_date(&folder, &day).unwrap();
        let date = std::fs::metadata(&folder).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap();
        std::fs::remove_file(&folder).unwrap();
        prop_assert_eq!(date.as_secs(), u64::from(days) * 86_400 + 43_200);
    }

    #[test]
    fn only_the_real_site_gets_your_account(user in "[a-z.:]{0,12}", host in "[a-z]{1,8}\\.(com|net)", path in "[a-z/?#@.]{0,12}") {
        let url = if user.is_empty() { format!("https://{host}/{path}") } else { format!("https://{user}@{host}/{path}") };
        prop_assert_eq!(links::is_at(&url, "bank.com"), host == "bank.com");
        prop_assert!(links::is_at(&url, &host), "{url}");
    }

    #[test]
    fn an_address_carries_any_text(words in "\\PC{0,40}") {
        let coded = lists::encode(&words);
        prop_assert!(coded.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.~%".contains(&byte)));
    }

    #[test]
    fn nothing_that_a_site_says_breaks_the_reader(json in "\\PC{0,80}|\\{\"_type\":\"playlist\",\"entries\":\\[(null|\\{\\}|1)?\\]\\}|\\{\"formats\":(null|\\[\\]|\\[1\\]|\\[\\{\\}\\]|3)\\}") {
        let _ = probe::read(&json, "https://a.com", Some(3));
        let _ = lists::from_text(&json);
        let _ = lists::subscriptions(&json);
        let _ = srt::lines(&json);
        let _ = ytdlp_core::errors::read(&json);
    }
}
