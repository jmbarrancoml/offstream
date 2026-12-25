//! From what a link has and what you chose, works out the exact files to download.

use crate::types::*;
use crate::{args, links};

/// The choice that a new link starts with, with the recipe of its site if there is one.
pub fn first(probe: &Probe, settings: &Settings) -> Choice {
    let usual = usual(probe, settings);
    let here = |place: &String| links::is_at(&probe.url, place) || probe.home.as_ref().is_some_and(|home| links::is_at(home, place));
    // The most precise place wins: a channel over its site.
    let best = settings.recipes.iter().filter_map(|recipe| Some((recipe.sites.iter().filter(|place| here(place)).map(String::len).max()?, recipe))).max_by_key(|(length, _)| *length);
    best.and_then(|(_, recipe)| with_recipe(&usual, recipe).ok()).unwrap_or(usual)
}

pub fn with_recipe(choice: &Choice, recipe: &Recipe) -> Result<Choice, String> {
    patched(choice, &recipe.choice).map(|choice| Choice { recipe: Some(recipe.id.clone()), ..choice })
}

/// A choice with some of its fields changed: `{ "folder": "…" }`.
pub fn patched(choice: &Choice, patch: &serde_json::Map<String, serde_json::Value>) -> Result<Choice, String> {
    let mut whole = serde_json::to_value(choice).map_err(|error| error.to_string())?;
    whole.as_object_mut().expect("a choice is an object").extend(patch.clone());
    serde_json::from_value(whole).map_err(|error| error.to_string())
}

pub fn usual(probe: &Probe, settings: &Settings) -> Choice {
    Choice {
        take: if probe.pictures.is_empty() && !probe.sounds.is_empty() { Take::Sound } else { Take::Video },
        height: settings.height,
        prefer: settings.prefer,
        format: None,
        container: Container::Auto,
        sound_format: SoundFormat::Original,
        languages: vec![],
        subtitles: None,
        clips: vec![],
        exact: false,
        folder: settings.folder.clone(),
        sort: settings.sort,
        name: None,
        date: settings.date,
        template: settings.template.clone(),
        no_emoji: settings.no_emoji,
        number: false,
        tags: Tags::default(),
        square_cover: false,
        split: false,
        join: false,
        mark: vec![],
        cut: vec![],
        target: Target::None,
        shape: Shape::Original,
        even: false,
        no_silence: false,
        tempo: 1.0,
        extras: vec![],
        from_start: false,
        private: false,
        after: After::Nothing,
        script: None,
        watched: false,
        args: vec![],
        recipe: None,
    }
}

pub fn plan(probe: &Probe, choice: &Choice) -> Plan {
    let picture = picture(probe, choice);
    let sounds = if choice.take == Take::Extras || picture.as_ref().is_some_and(|one| one.has_sound) { vec![] } else { sounds(probe, choice, picture.as_ref()) };
    let containers = containers(probe, choice, picture.as_ref());
    let ext = if probe.is_light() && choice.take != Take::Sound { "mp4".into() } else { ext(choice, picture.as_ref(), &sounds) };
    let mut plan = Plan {
        out: match (choice.take, choice.target) {
            (Take::Sound, _) | (_, Target::None) => ext.clone(),
            (_, Target::Editing) => "mov".into(),
            (_, Target::Gif) => "gif".into(),
            (_, Target::Anywhere | Target::Chat) => "mp4".into(),
        },
        bytes: bytes(probe, choice, picture.as_ref(), &sounds),
        qualities: qualities(probe, choice),
        picture,
        sounds,
        ext,
        containers,
        command: vec![],
    };
    plan.command = args::to_copy(probe, choice, &plan);
    plan
}

fn picture(probe: &Probe, choice: &Choice) -> Option<Picture> {
    if matches!(choice.take, Take::Sound | Take::Extras) {
        return None;
    }
    if let Some(exact) = probe.pictures.iter().find(|one| choice.format.as_deref() == Some(&one.format)) {
        return Some(exact.clone());
    }
    let fits: Vec<&Picture> = probe.pictures.iter().filter(|one| allowed(one, choice.container)).collect();
    let height = match choice.height {
        // The tallest that isn't taller than what you asked, or else the smallest there is.
        Some(most) => fits.iter().map(|one| one.height).filter(|height| *height <= most).max().or_else(|| fits.iter().map(|one| one.height).min()),
        // With "plays anywhere" and no height, the best picture is the best that plays anywhere.
        None if choice.prefer == Prefer::Compatible => fits.iter().filter(|one| plays_anywhere(one)).map(|one| one.height).max().or_else(|| fits.iter().map(|one| one.height).max()),
        None => fits.iter().map(|one| one.height).max(),
    }?;
    best_of(fits.into_iter().filter(|one| one.height == height), choice.prefer).cloned()
}

/// Like "1080p60 HDR". Nothing when the site doesn't say it.
pub fn quality_name(picture: &Picture) -> String {
    if picture.height == 0 {
        return String::new();
    }
    let fps = if picture.fps > 30.5 { format!("{:.0}", picture.fps) } else { String::new() };
    format!("{}p{fps}{}", picture.height, if picture.hdr { " HDR" } else { "" })
}

fn plays_anywhere(picture: &Picture) -> bool {
    // Many sites give plain files and don't say what is inside. An MP4 opens on more players than an AVI or an OGV.
    let codec = matches!(picture.codec, VideoCodec::H264 | VideoCodec::H265) || (picture.codec == VideoCodec::Other && picture.ext == "mp4");
    codec && !picture.hdr
}

fn allowed(picture: &Picture, container: Container) -> bool {
    container != Container::Webm || matches!(picture.codec, VideoCodec::Av1 | VideoCodec::Vp9)
}

fn best_of<'a>(pictures: impl Iterator<Item = &'a Picture>, prefer: Prefer) -> Option<&'a Picture> {
    let order = |list: [VideoCodec; 5], codec: VideoCodec| 5 - list.iter().position(|one| *one == codec).unwrap_or(5);
    use VideoCodec::*;
    pictures.max_by_key(|one| {
        let fps = one.fps.round() as u64;
        // Smaller is better for "small", so its size counts backwards. Without a size, the codec decides.
        let small = one.bytes.map_or(0, |bytes| u64::MAX - bytes);
        match prefer {
            Prefer::Compatible => (u64::from(!one.hdr), order([H264, H265, Av1, Vp9, Other], one.codec), fps),
            Prefer::Quality => (u64::from(one.hdr) * 1000 + fps, order([Av1, Vp9, H265, H264, Other], one.codec), 0),
            Prefer::Small => (small, order([Av1, H265, Vp9, H264, Other], one.codec), 0),
        }
    })
}

fn sounds(probe: &Probe, choice: &Choice, picture: Option<&Picture>) -> Vec<Sound> {
    let wanted: Vec<Option<&str>> = if choice.languages.is_empty() {
        probe.sounds.iter().find(|one| one.original).map(|one| one.language.as_deref()).into_iter().collect()
    } else {
        choice.languages.iter().map(|language| Some(language.as_str())).collect()
    };
    wanted.into_iter().filter_map(|language| best_sound(probe.sounds.iter().filter(|one| one.language.as_deref() == language), choice, picture)).cloned().collect()
}

fn best_sound<'a>(sounds: impl Iterator<Item = &'a Sound>, choice: &Choice, picture: Option<&Picture>) -> Option<&'a Sound> {
    use SoundCodec::*;
    // The codec that saves converting again. None when it makes no difference.
    let fits = match (choice.take, choice.sound_format, choice.container) {
        (Take::Sound, SoundFormat::M4a, _) => Some(Aac),
        (Take::Sound, SoundFormat::Opus, _) => Some(Opus),
        (Take::Sound, SoundFormat::Original, _) if choice.prefer == Prefer::Compatible => Some(Aac),
        (Take::Sound, ..) => None,
        (_, _, Container::Webm) => Some(Opus),
        (_, _, Container::Mp4) => Some(Aac),
        _ if choice.prefer == Prefer::Compatible => Some(Aac),
        _ => match picture.map(|one| one.codec) {
            Some(VideoCodec::Av1 | VideoCodec::Vp9) => Some(Opus),
            _ => Some(Aac),
        },
    };
    let kbps = |one: &Sound| one.kbps.unwrap_or(0.0);
    let score = |one: &Sound| -> f64 {
        let codec = if fits == Some(one.codec) { 1e6 } else { 0.0 };
        // Six channels and AC-3 sound wrong or silent on many players.
        let odd = if one.codec == Ac3 || one.channels.is_some_and(|n| n > 2) { -1e5 } else { 0.0 };
        let quality = match choice.prefer {
            // Below 60 kbps, a small file isn't worth how it sounds.
            Prefer::Small if kbps(one) >= 60.0 => 1000.0 - kbps(one),
            _ => kbps(one) * if one.codec == Opus { 1.3 } else { 1.0 },
        };
        codec + odd + quality
    };
    sounds.max_by(|a, b| score(a).total_cmp(&score(b)))
}

/// Which file types this link can give without converting anything.
fn containers(probe: &Probe, choice: &Choice, picture: Option<&Picture>) -> Vec<Container> {
    let Some(picture) = picture else { return vec![] };
    let fits = |one: &Picture| allowed(one, Container::Webm) && !one.has_sound;
    // Choosing WebM changes the picture to one that fits, unless you asked for an exact one.
    let any = if choice.format.is_some() { fits(picture) } else { probe.pictures.iter().any(fits) };
    let mut list = vec![Container::Auto, Container::Mp4, Container::Mkv];
    if any && probe.sounds.iter().any(|one| one.codec == SoundCodec::Opus) {
        list.push(Container::Webm);
    }
    list
}

fn ext(choice: &Choice, picture: Option<&Picture>, sounds: &[Sound]) -> String {
    let Some(picture) = picture else { return sound_ext(choice.sound_format, sounds.first()).into() };
    let all = |codecs: &[SoundCodec]| sounds.iter().all(|one| codecs.contains(&one.codec));
    match choice.container {
        Container::Mp4 => "mp4",
        Container::Webm if allowed(picture, Container::Webm) && !picture.has_sound && all(&[SoundCodec::Opus]) => "webm",
        Container::Mkv | Container::Webm => "mkv",
        Container::Auto if picture.has_sound => return if picture.ext == "unknown_video" { "mp4".into() } else { picture.ext.clone() },
        Container::Auto if picture.codec != VideoCodec::Other && all(&[SoundCodec::Aac, SoundCodec::Mp3, SoundCodec::Ac3]) => "mp4",
        Container::Auto if allowed(picture, Container::Webm) && sounds.len() == 1 && all(&[SoundCodec::Opus]) => "webm",
        Container::Auto => "mkv",
    }
    .into()
}

pub fn sound_ext(format: SoundFormat, source: Option<&Sound>) -> &'static str {
    match format {
        SoundFormat::Mp3 => "mp3",
        SoundFormat::M4a => "m4a",
        SoundFormat::Opus => "opus",
        SoundFormat::Flac => "flac",
        SoundFormat::Wav => "wav",
        SoundFormat::Original => match source.map(|one| one.codec) {
            Some(SoundCodec::Opus) => "opus",
            Some(SoundCodec::Mp3) => "mp3",
            _ => "m4a",
        },
    }
}

/// The part of the video that the clips take, from 0 to 1.
fn share(probe: &Probe, choice: &Choice) -> f64 {
    match probe.duration {
        Some(duration) if duration > 0.0 && !choice.clips.is_empty() => choice.clips.iter().map(|clip| clip.to - clip.from).sum::<f64>() / duration,
        _ => 1.0,
    }
}

fn bytes(probe: &Probe, choice: &Choice, picture: Option<&Picture>, sounds: &[Sound]) -> Option<u64> {
    let sound: Option<u64> = sounds.iter().map(|one| one.bytes).sum();
    // A converted sound weighs what its new format says.
    let kbps = match choice.sound_format {
        SoundFormat::Original => None,
        SoundFormat::Mp3 => Some(245.0),
        SoundFormat::M4a | SoundFormat::Opus => sounds.first().and_then(|one| one.kbps).or(Some(160.0)),
        SoundFormat::Flac => Some(800.0),
        SoundFormat::Wav => Some(1536.0),
    };
    let converted = || kbps.zip(probe.duration).map(|(kbps, duration)| (kbps * 125.0 * duration) as u64);
    let total = match (choice.take, picture) {
        (Take::Sound, _) => converted().or(sound.filter(|bytes| *bytes > 0)),
        (_, Some(picture)) => picture.bytes.zip(sound).map(|(a, b)| a + b + if choice.take == Take::Both { converted().unwrap_or(b) } else { 0 }),
        _ => None,
    }?;
    Some((total as f64 * share(probe, choice)) as u64)
}

/// Each height the link has, with what it would weigh.
fn qualities(probe: &Probe, choice: &Choice) -> Vec<Quality> {
    if matches!(choice.take, Take::Sound | Take::Extras) {
        return vec![];
    }
    let mut heights: Vec<u32> = probe.pictures.iter().map(|one| one.height).filter(|height| *height > 0).collect();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    heights
        .into_iter()
        .filter_map(|height| {
            let one = Choice { height: Some(height), format: None, ..choice.clone() };
            let picture = picture(probe, &one).filter(|picture| picture.height == height)?;
            let sounds = if picture.has_sound { vec![] } else { sounds(probe, &one, Some(&picture)) };
            Some(Quality { height, fps: picture.fps, hdr: picture.hdr, bytes: bytes(probe, &one, Some(&picture), &sounds) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Probe {
        let path = format!("{}/tests/data/{name}.json", env!("CARGO_MANIFEST_DIR"));
        crate::probe::parse(&std::fs::read_to_string(path).unwrap(), "https://example.com").unwrap()
    }

    fn with(probe: &Probe, change: impl FnOnce(&mut Choice)) -> Plan {
        let mut choice = first(probe, &Settings::default());
        change(&mut choice);
        plan(probe, &choice)
    }

    #[test]
    fn a_new_link_takes_the_best_that_plays_anywhere() {
        let plan = with(&read("bbb"), |_| {});
        let picture = plan.picture.unwrap();
        assert_eq!((picture.height, picture.codec), (1080, VideoCodec::H264));
        assert_eq!(plan.sounds[0].codec, SoundCodec::Aac);
        assert_eq!(plan.sounds[0].channels, Some(2));
        assert_eq!(plan.ext, "mp4");
    }

    #[test]
    fn of_plain_files_it_takes_the_mp4() {
        let file = |id: &str, ext: &str, height: u32| serde_json::json!({ "format_id": id, "ext": ext, "height": height });
        let info = serde_json::json!({ "title": "a", "formats": [file("0", "ogv", 300), file("1", "mp4", 360), file("2", "avi", 720)] });
        let probe = crate::probe::parse(&info.to_string(), "https://example.com").unwrap();
        assert_eq!(with(&probe, |_| {}).ext, "mp4");
        assert_eq!(with(&probe, |choice| choice.height = Some(720)).ext, "avi");
    }

    #[test]
    fn asking_for_4k_gives_4k() {
        let plan = with(&read("bbb"), |choice| choice.height = Some(2160));
        assert_eq!(plan.picture.unwrap().height, 2160);
        assert_eq!(plan.qualities[0].height, 2160);
        assert_eq!(plan.ext, "mp4");
    }

    #[test]
    fn after_an_exact_format_you_can_still_choose_the_rest() {
        let probe = read("bbb");
        let usual = with(&probe, |_| {});
        let small = probe.pictures.last().unwrap().format.clone();
        let exact = with(&probe, |choice| choice.format = Some(small.clone()));
        assert_eq!(exact.picture.unwrap().format, small);
        assert_eq!(exact.qualities, usual.qualities);
    }

    #[test]
    fn a_height_the_link_lacks_goes_down_and_never_fails() {
        let probe = read("bbb");
        assert_eq!(with(&probe, |choice| choice.height = Some(900)).picture.unwrap().height, 720);
        assert_eq!(with(&probe, |choice| choice.height = Some(10)).picture.unwrap().height, 144);
    }

    #[test]
    fn best_picture_and_smallest_file_choose_other_codecs() {
        let probe = read("bbb");
        let best = with(&probe, |choice| choice.prefer = Prefer::Quality);
        assert_eq!((best.picture.as_ref().unwrap().codec, best.sounds[0].codec, best.ext.as_str()), (VideoCodec::Av1, SoundCodec::Opus, "webm"));
        let small = with(&probe, |choice| (choice.prefer, choice.height) = (Prefer::Small, Some(1080)));
        let least = probe.pictures.iter().filter(|one| one.height == 1080).filter_map(|one| one.bytes).min();
        assert_eq!(small.picture.unwrap().bytes, least);
    }

    #[test]
    fn webm_only_holds_what_fits_in_it() {
        let plan = with(&read("bbb"), |choice| choice.container = Container::Webm);
        assert!(matches!(plan.picture.unwrap().codec, VideoCodec::Av1 | VideoCodec::Vp9));
        assert_eq!((plan.sounds[0].codec, plan.ext.as_str()), (SoundCodec::Opus, "webm"));
    }

    #[test]
    fn a_clip_weighs_its_part() {
        let probe = read("bbb");
        let whole = with(&probe, |_| {}).bytes.unwrap() as f64;
        let half = with(&probe, |choice| choice.clips = vec![Clip { from: 0.0, to: 317.5 }]).bytes.unwrap() as f64;
        assert!((half / whole - 0.5).abs() < 0.01);
    }

    #[test]
    fn sound_takes_the_source_that_needs_no_converting() {
        let probe = read("bbb");
        let of = |format| with(&probe, |choice| (choice.take, choice.sound_format) = (Take::Sound, format));
        assert_eq!(of(SoundFormat::Opus).sounds[0].codec, SoundCodec::Opus);
        assert_eq!(of(SoundFormat::M4a).sounds[0].codec, SoundCodec::Aac);
        assert_eq!(of(SoundFormat::Mp3).ext, "mp3");
        assert!(of(SoundFormat::Original).picture.is_none());
    }

    fn picture(height: u32, fps: f64, codec: VideoCodec) -> Picture {
        Picture { format: format!("{height}-{fps}"), height, fps, codec, hdr: false, ext: "mp4".into(), bytes: None, has_sound: false }
    }

    fn sound(codec: SoundCodec, kbps: f64) -> Sound {
        Sound { format: format!("{codec:?}-{kbps}"), language: None, original: true, codec, kbps: Some(kbps), channels: Some(2), ext: "m4a".into(), bytes: None }
    }

    #[test]
    fn a_quality_says_what_makes_it_different() {
        let name = |height, fps, hdr| quality_name(&Picture { hdr, ..picture(height, fps, VideoCodec::H264) });
        assert_eq!([name(1080, 59.94, true), name(720, 30.0, false), name(2160, 24.0, true), name(0, 60.0, true)], ["1080p60 HDR", "720p", "2160p HDR", ""]);
    }

    #[test]
    fn the_best_picture_moves_better_and_then_comes_the_codec() {
        let probe = Probe { pictures: vec![picture(1080, 30.0, VideoCodec::Av1), picture(1080, 60.0, VideoCodec::H264), picture(1080, 60.0, VideoCodec::Vp9)], ..Probe::light("https://a.com/1", "a") };
        let codec = |prefer| with(&probe, |choice| choice.prefer = prefer).picture.unwrap().codec;
        assert_eq!([codec(Prefer::Quality), codec(Prefer::Compatible)], [VideoCodec::Vp9, VideoCodec::H264]);
    }

    #[test]
    fn the_sound_is_the_one_that_goes_with_the_rest() {
        use SoundCodec::*;
        let of = |sounds: &[(SoundCodec, f64)], change: &dyn Fn(&mut Choice)| {
            let probe = Probe { pictures: vec![picture(1080, 30.0, VideoCodec::Av1)], sounds: sounds.iter().map(|(codec, kbps)| sound(*codec, *kbps)).collect(), ..Probe::light("https://a.com/1", "a") };
            let one = with(&probe, |choice| change(choice)).sounds.remove(0);
            (one.codec, one.kbps.unwrap())
        };
        // Opus sounds better than AAC with fewer bits.
        assert_eq!(of(&[(Aac, 160.0), (Opus, 130.0)], &|choice| (choice.take, choice.prefer) = (Take::Sound, Prefer::Quality)), (Opus, 130.0));
        assert_eq!(of(&[(Aac, 256.0), (Opus, 100.0)], &|choice| (choice.take, choice.sound_format) = (Take::Sound, SoundFormat::Opus)), (Opus, 100.0));
        assert_eq!(of(&[(Aac, 128.0), (Opus, 160.0)], &|choice| (choice.container, choice.prefer) = (Container::Mp4, Prefer::Quality)), (Aac, 128.0));
        assert_eq!(of(&[(Aac, 128.0), (Opus, 160.0)], &|choice| choice.prefer = Prefer::Quality), (Opus, 160.0));
        // The smallest that still sounds well.
        assert_eq!(of(&[(Aac, 48.0), (Aac, 128.0), (Aac, 64.0)], &|choice| (choice.take, choice.prefer) = (Take::Sound, Prefer::Small)), (Aac, 64.0));
    }

    #[test]
    fn offers_only_what_the_link_can_give() {
        use Container::*;
        let probe = read("bbb");
        let whole = Probe { pictures: vec![Picture { has_sound: true, ..picture(720, 30.0, VideoCodec::Vp9) }, picture(0, 0.0, VideoCodec::H264)], ..Probe::light("https://a.com/1", "a") };
        assert_eq!(with(&probe, |_| {}).containers, [Auto, Mp4, Mkv, Webm]);
        assert_eq!(with(&probe, |choice| choice.format = Some("299".into())).containers, [Auto, Mp4, Mkv]);
        assert_eq!(with(&whole, |_| {}).containers, [Auto, Mp4, Mkv]);
        assert_eq!(with(&probe, |choice| choice.take = Take::Sound).containers, []);
        // One of the pictures doesn't say its height.
        assert_eq!(with(&whole, |_| {}).qualities.iter().map(|one| one.height).collect::<Vec<_>>(), [720]);
    }

    #[test]
    fn a_picture_with_its_sound_or_the_text_alone_need_no_other_sound() {
        let probe = Probe { pictures: vec![Picture { has_sound: true, ..picture(720, 30.0, VideoCodec::H264) }], ..read("bbb") };
        assert!(with(&probe, |_| {}).sounds.is_empty());
        assert!(with(&read("bbb"), |choice| choice.take = Take::Extras).sounds.is_empty());
    }

    #[test]
    fn the_name_ends_in_what_the_file_will_be() {
        let light = Probe::light("https://a.com/1", "a");
        assert_eq!(with(&light, |_| {}).ext, "mp4");
        assert_eq!(with(&light, |choice| (choice.take, choice.sound_format) = (Take::Sound, SoundFormat::Flac)).ext, "flac");
        let original = |codec| sound_ext(SoundFormat::Original, Some(&sound(codec, 128.0)));
        assert_eq!([original(SoundCodec::Opus), original(SoundCodec::Mp3), original(SoundCodec::Aac)], ["opus", "mp3", "m4a"]);
    }

    #[test]
    fn a_converted_sound_weighs_what_its_format_says() {
        let probe = Probe { duration: Some(100.0), sounds: vec![sound(SoundCodec::Aac, 128.0)], ..Probe::light("https://a.com/1", "a") };
        let bytes = |format| with(&probe, |choice| (choice.take, choice.sound_format) = (Take::Sound, format)).bytes;
        assert_eq!([bytes(SoundFormat::Mp3), bytes(SoundFormat::Opus), bytes(SoundFormat::Wav)], [Some(3_062_500), Some(1_600_000), Some(19_200_000)]);
        // Nobody knows what this one weighs, and zero would be a lie.
        assert_eq!(bytes(SoundFormat::Original), None);
        assert_eq!(with(&Probe { sounds: vec![], ..probe.clone() }, |choice| choice.take = Take::Sound).bytes, None);
    }

    #[test]
    fn a_recipe_applies_to_its_site_and_a_closer_one_wins() {
        let recipe = |id: &str, site: &str, choice: serde_json::Value| Recipe { id: id.into(), name: id.into(), choice: choice.as_object().unwrap().clone(), sites: vec![site.into()] };
        let settings = Settings {
            recipes: vec![recipe("site", "youtube.com", serde_json::json!({ "height": 720 })), recipe("channel", "youtube.com/@blender", serde_json::json!({ "take": "sound", "soundFormat": "mp3" }))],
            ..Default::default()
        };
        let probe = |home: &str| Probe { home: Some(home.into()), ..Probe::light("https://www.youtube.com/watch?v=a", "a") };
        let choice = first(&probe("https://www.youtube.com/@other"), &settings);
        assert_eq!((choice.height, choice.take, choice.recipe.as_deref()), (Some(720), Take::Video, Some("site")));
        let choice = first(&probe("https://www.youtube.com/@Blender"), &settings);
        assert_eq!((choice.height, choice.take, choice.sound_format), (None, Take::Sound, SoundFormat::Mp3));
    }

    #[test]
    fn a_site_with_whole_files_joins_nothing() {
        let json = r#"{"title":"a","duration":10,"formats":[{"format_id":"hd","ext":"mp4","vcodec":"avc1","acodec":"mp4a","width":1280,"height":720,"tbr":800}]}"#;
        let plan = with(&crate::probe::parse(json, "https://example.com").unwrap(), |_| {});
        assert!(plan.sounds.is_empty());
        assert_eq!((plan.bytes, plan.ext.as_str()), (Some(1_000_000), "mp4"));
    }
}
