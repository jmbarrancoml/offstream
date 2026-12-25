//! Turns the output of `yt-dlp -J` into a `Probe`.

use crate::types::*;
use serde_json::Value;
use std::collections::HashMap;

/// The most sheets of frames to load for one video. A long one takes smaller frames instead.
const MOST_SHEETS: usize = 40;

/// What a link turns out to be.
#[derive(Debug)]
pub enum Found {
    Video(Probe),
    List(Probe, List),
    /// The page only points to another one.
    Elsewhere(String),
}

/// The message for a list without videos. It's an error for a download, but not for a new channel that you follow.
pub const EMPTY: &str = "The list is empty";

/// `most` is how many videos yt-dlp was asked for in each list. Reaching it means that there may be more.
pub fn read(json: &str, url: &str, most: Option<usize>) -> Result<Found, Trouble> {
    let mut info: Value = serde_json::from_str(json).map_err(|error| Trouble::new(TroubleKind::Unknown, error))?;
    if info["_type"] != "playlist" {
        return video(&info, url).map(Found::Video);
    }
    let search = info["extractor_key"].as_str().is_some_and(|key| key.contains("Search"));
    // Many pages with one video come as a list of one.
    if let Some([only]) = info["entries"].as_array_mut().map(Vec::as_mut_slice).filter(|_| !search) {
        if only["_type"] != "playlist" && only["_type"] != "url" {
            return video(only, url).map(Found::Video);
        }
        if let ("url", Some(there)) = (only["_type"].as_str().unwrap_or_default(), text(only, "url")).clone() {
            return Ok(Found::Elsewhere(there));
        }
    }

    let mut entries = vec![];
    let mut more = false;
    gather(&info, url, EntryKind::Video, most, &mut entries, &mut more);
    if entries.is_empty() {
        return Err(Trouble::new(TroubleKind::Gone, EMPTY));
    }
    let channel = matches!(info["extractor_key"].as_str(), Some("YoutubeTab")) && text(&info, "id").is_none_or(|id| !id.starts_with("PL") && !id.starts_with("OL")) && (info["channel_id"].is_string() || info["channel"].is_string()) && !url.contains("list=");
    let kind = if search {
        ListKind::Search
    } else if entries.iter().all(|one| one.item.is_some()) {
        ListKind::Page
    } else if channel {
        ListKind::Channel
    } else {
        ListKind::List
    };
    let title = text(&info, "title").unwrap_or_else(|| crate::links::address(url).into());
    // "Blender - Videos" is the channel Blender.
    let title = if channel { ["Videos", "Shorts", "Live"].iter().find_map(|tab| title.strip_suffix(&format!(" - {tab}"))).unwrap_or(&title).into() } else { title };
    let address = text(&info, "webpage_url").filter(|there| crate::links::is_web(there)).unwrap_or_else(|| url.into());
    let probe = Probe {
        id: text(&info, "id").unwrap_or_default(),
        site: site(&info),
        author: author(&info),
        home: home(&info),
        thumbnail: thumbnail(&info).or_else(|| entries[0].thumbnail.clone()),
        ..Probe::light(&address, &title)
    };
    Ok(Found::List(probe, List { kind, url: address, title, entries, more }))
}

/// Puts the videos of a list, and of the lists inside it, one after another.
fn gather(list: &Value, url: &str, kind: EntryKind, most: Option<usize>, out: &mut Vec<Entry>, more: &mut bool) {
    let page = text(list, "webpage_url").unwrap_or_else(|| url.into());
    let kind = match page.trim_end_matches('/').rsplit('/').next() {
        Some("shorts") => EntryKind::Short,
        Some("streams") => EntryKind::Live,
        _ => kind,
    };
    let entries: Vec<&Value> = list["entries"].as_array().into_iter().flatten().filter(|one| !one.is_null()).collect();
    let videos = entries.iter().filter(|one| one["_type"] != "playlist").count();
    *more |= most.is_some_and(|most| videos >= most);
    for (at, one) in entries.iter().enumerate() {
        if one["_type"] == "playlist" {
            gather(one, &page, kind, most, out, more);
            continue;
        }
        let there = text(one, "webpage_url").or_else(|| text(one, "url")).unwrap_or_else(|| page.clone());
        // Several videos in one page share its address, so their place tells them apart.
        let alone = entries.iter().filter(|other| other["webpage_url"] == one["webpage_url"]).count() == 1 || one["_type"] == "url";
        let title = text(one, "title");
        let closed = matches!(one["availability"].as_str(), Some("subscriber_only" | "premium_only" | "needs_auth" | "private")) || matches!(title.as_deref(), Some("[Private video]" | "[Deleted video]"));
        let kind = match one["live_status"].as_str() {
            Some("is_live" | "was_live" | "is_upcoming") => EntryKind::Live,
            _ if there.contains("/shorts/") => EntryKind::Short,
            _ => kind,
        };
        out.push(Entry {
            item: (!alone).then_some(at as u32 + 1),
            id: text(one, "id").unwrap_or_default(),
            title: title.unwrap_or_else(|| crate::links::address(&there).into()),
            author: author(one),
            duration: one["duration"].as_f64(),
            thumbnail: thumbnail(one),
            published: published(one),
            url: if alone { there } else { page.clone() },
            kind,
            closed,
            had: false,
        });
    }
}

fn author(info: &Value) -> Option<String> {
    ["artist", "channel", "uploader", "creator"].iter().find_map(|key| text(info, key))
}

fn home(info: &Value) -> Option<String> {
    ["uploader_url", "channel_url"].iter().find_map(|key| text(info, key))
}

/// The largest picture that isn't a banner.
fn thumbnail(info: &Value) -> Option<String> {
    let wide = |one: &&Value| one["width"].as_f64().zip(one["height"].as_f64()).is_none_or(|(width, height)| width / height < 2.5);
    text(info, "thumbnail").or_else(|| info["thumbnails"].as_array()?.iter().rev().filter(wide).find_map(|one| text(one, "url")))
}

fn published(info: &Value) -> Option<String> {
    let written = text(info, "upload_date").filter(|date| date.len() == 8 && date.is_ascii()).map(|date| format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..]));
    written.or_else(|| info["timestamp"].as_f64().map(crate::files::day_of))
}

/// Reads a link that is one video.
pub fn parse(json: &str, url: &str) -> Result<Probe, Trouble> {
    match read(json, url, None)? {
        Found::Video(probe) => Ok(probe),
        Found::List(probe, _) => Err(Trouble::new(TroubleKind::Unknown, format!("{} is a list", probe.title))),
        Found::Elsewhere(there) => Err(Trouble::new(TroubleKind::Unknown, format!("The video is at {there}"))),
    }
}

fn video(info: &Value, url: &str) -> Result<Probe, Trouble> {
    let formats = info["formats"].as_array().cloned().unwrap_or_else(|| vec![info.clone()]);
    let usable: Vec<&Value> = formats.iter().filter(|format| format["has_drm"] != true).collect();
    // A video without formats isn't DRM. The site gave none, and yt-dlp says why in a warning.
    if usable.is_empty() && !formats.is_empty() {
        return Err(Trouble::new(TroubleKind::Protected, "Every format has DRM"));
    }
    let duration = info["duration"].as_f64();

    Ok(Probe {
        url: text(info, "webpage_url").unwrap_or_else(|| url.into()),
        item: None,
        id: text(info, "id").unwrap_or_default(),
        site: site(info),
        title: text(info, "title").unwrap_or_else(|| url.into()),
        author: author(info),
        home: home(info),
        duration,
        thumbnail: thumbnail(info),
        published: published(info),
        live: match info["live_status"].as_str() {
            Some("is_live") => Live::Now,
            Some("is_upcoming") => Live::Upcoming,
            _ => Live::No,
        },
        pictures: pictures(&usable, duration),
        sounds: sounds(&usable, duration),
        subtitles: subtitles(info),
        chapters: info["chapters"].as_array().into_iter().flatten().filter_map(chapter).collect(),
        strip: duration.and_then(|_| strip(&formats)),
        photos: None,
        from: None,
    })
}

fn text(from: &Value, key: &str) -> Option<String> {
    from[key].as_str().map(str::trim).filter(|value| !value.is_empty()).map(Into::into)
}

fn site(info: &Value) -> String {
    match info["extractor_key"].as_str() {
        Some("Youtube") => "YouTube".into(),
        // For "Generic" and "HTML5MediaEmbed" the app shows the domain, because those names mean nothing to you.
        Some("Generic" | "HTML5MediaEmbed") | None => text(info, "webpage_url_domain").unwrap_or_default(),
        Some(name) => name.into(),
    }
}

fn chapter(from: &Value) -> Option<Chapter> {
    Some(Chapter { title: text(from, "title")?, from: from["start_time"].as_f64()?, to: from["end_time"].as_f64()? })
}

fn has(format: &Value, codec: &str) -> bool {
    format[codec].as_str().is_some_and(|name| name != "none")
}

/// Whether a format is audio only. X and other sites with streams say that there is no picture but leave out the audio codec.
fn is_sound(format: &Value) -> bool {
    !has(format, "vcodec") && (has(format, "acodec") || (format["vcodec"] == "none" && format["acodec"].is_null()))
}

fn is_storyboard(format: &Value) -> bool {
    format["protocol"] == "mhtml"
}

/// The size that the site gives, or an estimate from the bitrate.
fn size(format: &Value, duration: Option<f64>) -> Option<u64> {
    let declared = format["filesize"].as_f64().or(format["filesize_approx"].as_f64());
    let worked_out = || Some(format["tbr"].as_f64()? * 1000.0 / 8.0 * duration?);
    declared.or_else(worked_out).filter(|bytes| *bytes >= 1.0).map(|bytes| bytes as u64)
}

/// The "1080" of "1080p". YouTube writes it in a note ("1080p60"). Elsewhere it comes from the size:
/// a film of 1920×800 is 1080p, and so is a vertical video of 1080×1920.
fn quality(format: &Value) -> u32 {
    let note = format["format_note"].as_str().unwrap_or_default();
    let digits = note.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 2 && note[digits..].starts_with('p') {
        return note[..digits].parse().unwrap_or(0);
    }
    match (format["width"].as_u64(), format["height"].as_u64()) {
        (Some(w), Some(h)) if w > 0 && h > 0 => w.min(h).max((w.max(h) as f64 * 9.0 / 16.0).round() as u64) as u32,
        (_, Some(h)) => h as u32,
        _ => 0,
    }
}

fn pictures(formats: &[&Value], duration: Option<f64>) -> Vec<Picture> {
    let mut best: HashMap<(u32, u64, String, bool, String, bool), Picture> = HashMap::new();
    // A direct link to a file doesn't say its codecs. The app skips it if other formats do.
    let says_nothing = formats.iter().all(|format| !has(format, "vcodec") && !is_sound(format));
    for format in formats {
        let unknown = says_nothing && format["vcodec"].is_null() && !is_storyboard(format);
        if !has(format, "vcodec") && !unknown {
            continue;
        }
        let codec = match format["vcodec"].as_str().unwrap_or_default() {
            name if name.starts_with("avc") || name.starts_with("h264") => VideoCodec::H264,
            name if name.starts_with("hev") || name.starts_with("hvc") || name.starts_with("h265") => VideoCodec::H265,
            name if name.starts_with("av01") => VideoCodec::Av1,
            name if name.starts_with("vp9") || name.starts_with("vp09") => VideoCodec::Vp9,
            _ => VideoCodec::Other,
        };
        let picture = Picture {
            format: text(format, "format_id").unwrap_or_default(),
            height: quality(format),
            fps: format["fps"].as_f64().unwrap_or(0.0),
            codec,
            hdr: format["dynamic_range"].as_str().is_some_and(|range| range != "SDR"),
            ext: text(format, "ext").unwrap_or_else(|| "mp4".into()),
            bytes: size(format, duration),
            has_sound: unknown || has(format, "acodec"),
        };
        // The same picture often comes as a file and as a stream. The app keeps the file, which has a size.
        let exact = |id: &str| formats.iter().any(|one| one["format_id"] == *id && !one["filesize"].is_null());
        let key = (picture.height, picture.fps.round() as u64, format!("{codec:?}"), picture.hdr, picture.ext.clone(), picture.has_sound);
        match best.get(&key) {
            Some(old) if (exact(&old.format), old.bytes) >= (exact(&picture.format), picture.bytes) => {}
            _ => {
                best.insert(key, picture);
            }
        }
    }
    let mut list: Vec<Picture> = best.into_values().collect();
    // A format with picture and sound together is only useful if there is no separate picture of that size.
    let apart: Vec<u32> = list.iter().filter(|one| !one.has_sound).map(|one| one.height).collect();
    list.retain(|one| !one.has_sound || !apart.contains(&one.height));
    list.sort_by(|a, b| (b.height, b.hdr, b.fps as u64, b.bytes).cmp(&(a.height, a.hdr, a.fps as u64, a.bytes)).then_with(|| a.format.cmp(&b.format)));
    list
}

fn sounds(formats: &[&Value], duration: Option<f64>) -> Vec<Sound> {
    let only_sound: Vec<&&Value> = formats
        .iter()
        .filter(|format| is_sound(format))
        // YouTube repeats each one with the volume evened out.
        .filter(|format| !format["format_id"].as_str().is_some_and(|id| id.ends_with("-drc")))
        .collect();
    let preference = |format: &Value| format["language_preference"].as_i64().unwrap_or(-1);
    let highest = only_sound.iter().map(|format| preference(format)).max().unwrap_or(-1);
    // If none is marked as the original, the app takes the first language.
    let marked = only_sound.iter().any(|format| preference(format) < highest);
    let first = only_sound.first().and_then(|format| text(format, "language"));

    let mut list: Vec<Sound> = only_sound
        .iter()
        .map(|format| {
            let language = text(format, "language");
            Sound {
                format: text(format, "format_id").unwrap_or_default(),
                original: if marked { preference(format) == highest } else { language == first },
                language,
                codec: match format["acodec"].as_str().unwrap_or_default() {
                    name if name.starts_with("mp4a") || name.starts_with("aac") => SoundCodec::Aac,
                    name if name.starts_with("opus") => SoundCodec::Opus,
                    name if name.starts_with("mp3") => SoundCodec::Mp3,
                    name if name.starts_with("ac-3") || name.starts_with("ec-3") => SoundCodec::Ac3,
                    // If the site doesn't give the codec, it comes from the file type. MP4 usually has AAC.
                    "" if matches!(format["ext"].as_str(), Some("mp4" | "m4a")) => SoundCodec::Aac,
                    _ => SoundCodec::Other,
                },
                kbps: format["abr"].as_f64().or(format["tbr"].as_f64()).filter(|kbps| *kbps > 0.0),
                channels: format["audio_channels"].as_u64().map(|n| n as u32),
                ext: text(format, "ext").unwrap_or_else(|| "m4a".into()),
                bytes: size(format, duration),
            }
        })
        .collect();
    list.sort_by(|a, b| b.original.cmp(&a.original).then(b.kbps.unwrap_or(0.0).total_cmp(&a.kbps.unwrap_or(0.0))));
    list
}

fn subtitles(info: &Value) -> Vec<Subtitle> {
    let read = |key: &str, automatic: bool| -> Vec<Subtitle> {
        let languages = info[key].as_object().into_iter().flatten();
        languages
            // The chat of a live video comes as if it were a subtitle.
            .filter(|(language, tracks)| *language != "live_chat" && tracks.as_array().is_some_and(|tracks| !tracks.is_empty()))
            .map(|(language, tracks)| Subtitle { language: language.clone(), name: text(&tracks[0], "name").unwrap_or_else(|| language.clone()), automatic })
            .collect()
    };
    let written = read("subtitles", false);
    let automatic = read("automatic_captions", true).into_iter().filter(|one| !written.iter().any(|other| other.language == one.language));
    let mut list = written.clone();
    list.extend(automatic);
    list
}

fn strip(formats: &[Value]) -> Option<Strip> {
    let mut boards: Vec<&Value> = formats.iter().filter(|format| is_storyboard(format) && format["fps"].as_f64().is_some_and(|fps| fps > 0.0)).collect();
    boards.sort_by_key(|format| std::cmp::Reverse(format["height"].as_u64()));
    let sheets = |format: &Value| -> Vec<String> { format["fragments"].as_array().into_iter().flatten().filter_map(|one| text(one, "url")).collect() };
    let board = boards.iter().find(|format| (1..=MOST_SHEETS).contains(&sheets(format).len()))?;
    Some(Strip {
        width: board["width"].as_f64()?,
        height: board["height"].as_f64()?,
        columns: board["columns"].as_u64()? as u32,
        rows: board["rows"].as_u64()? as u32,
        every: 1.0 / board["fps"].as_f64()?,
        sheets: sheets(board),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn read(name: &str) -> Probe {
        let path = format!("{}/tests/data/{name}.json", env!("CARGO_MANIFEST_DIR"));
        parse(&std::fs::read_to_string(path).unwrap(), "https://example.com").unwrap()
    }

    #[test]
    fn reads_a_youtube_video() {
        let probe = read("bbb");
        assert_eq!(probe.site, "YouTube");
        assert_eq!(probe.author.as_deref(), Some("Blender"));
        assert_eq!(probe.published.as_deref(), Some("2014-11-10"));
        assert_eq!(probe.duration, Some(635.0));
        assert_eq!(probe.pictures[0].height, 2160);
        assert!(probe.pictures.iter().all(|one| one.bytes.is_some() && one.height > 0));
        assert!(probe.sounds.iter().all(|one| one.original && !one.format.ends_with("-drc")));
        let strip = probe.strip.unwrap();
        assert_eq!((strip.height, strip.columns, strip.rows), (180.0, 3, 3));
        assert!((strip.every - 4.96).abs() < 0.01, "a frame every {} s", strip.every);
    }

    #[test]
    fn a_wide_film_keeps_the_name_of_its_quality() {
        let heights: Vec<u32> = read("sintel").pictures.iter().map(|one| one.height).collect();
        assert!(heights.contains(&1080) && !heights.contains(&818), "{heights:?}");
        let of = |width: u64, height: u64| quality(&serde_json::json!({ "width": width, "height": height }));
        assert_eq!((of(1920, 800), of(1080, 1920), of(640, 480)), (1080, 1080, 480));
        // Some sites write a zero for what they don't know.
        assert_eq!((of(0, 480), of(640, 0)), (480, 0));
        assert_eq!(quality(&serde_json::json!({ "format_note": "1080p60 HDR", "width": 2048, "height": 872 })), 1080);
        assert_eq!(quality(&serde_json::json!({})), 0);
    }

    #[test]
    fn written_subtitles_come_before_automatic_ones() {
        let subtitles = read("sintel").subtitles;
        assert!(!subtitles[0].automatic);
        assert_eq!(subtitles.iter().filter(|one| one.language == "es-3pK74FgVxOs").count(), 1);
        // The chat of a live video isn't one, and neither is a language without files.
        let json = serde_json::json!({ "title": "a", "subtitles": { "en": [{ "ext": "vtt" }], "fr": [], "live_chat": [{ "ext": "json" }] } });
        let languages: Vec<String> = parse(&json.to_string(), "u").unwrap().subtitles.into_iter().map(|one| one.language).collect();
        assert_eq!(languages, ["en"]);
    }

    #[test]
    fn finds_the_original_language_of_a_dubbed_video() {
        let sound = |id: &str, language: &str, preference: i64| serde_json::json!({ "format_id": id, "acodec": "mp4a.40.2", "vcodec": "none", "abr": 128, "language": language, "language_preference": preference });
        let json = serde_json::json!({ "title": "x", "formats": [sound("a", "es", -1), sound("b", "en", 10)] });
        let probe = parse(&json.to_string(), "https://example.com").unwrap();
        let original: Vec<_> = probe.sounds.iter().filter(|one| one.original).map(|one| one.language.as_deref()).collect();
        assert_eq!(original, [Some("en")]);
    }

    /// The formats of a post of X in December 2026. The app used to skip the sounds and save a silent video.
    #[test]
    fn a_video_of_x_keeps_its_sound() {
        let sound = |rate: &str| serde_json::json!({ "format_id": format!("hls-audio-{rate}-Audio"), "ext": "mp4", "vcodec": "none", "acodec": null });
        let file = |id: &str, height: u32| serde_json::json!({ "format_id": id, "ext": "mp4", "vcodec": null, "acodec": null, "height": height });
        let stream = |id: &str, height: u32| serde_json::json!({ "format_id": id, "ext": "mp4", "vcodec": "avc1.64001F", "acodec": "none", "height": height });
        let formats = [sound("32000"), sound("64000"), sound("128000"), file("http-832", 360), stream("hls-343", 360), file("http-2176", 720), stream("hls-716", 720)];
        let probe = parse(&serde_json::json!({ "title": "x", "extractor_key": "Twitter", "formats": formats }).to_string(), "https://x.com/a/status/1").unwrap();
        let plan = crate::choice::plan(&probe, &crate::choice::first(&probe, &Default::default()));
        assert_eq!((plan.picture.unwrap().format.as_str(), plan.sounds[0].format.as_str(), plan.ext.as_str()), ("hls-716", "hls-audio-128000-Audio", "mp4"));
        assert!(probe.sounds.iter().all(|one| one.codec == SoundCodec::Aac));
    }

    #[test]
    fn takes_from_each_site_what_it_says() {
        let read = |more: Value| {
            let mut info = serde_json::json!({ "title": "a", "formats": [{ "format_id": "0", "ext": "mp4", "vcodec": "avc1", "acodec": "mp4a", "height": 720 }] });
            info.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            parse(&info.to_string(), "https://a.com/1").unwrap()
        };
        let bare = read(serde_json::json!({}));
        assert_eq!((bare.url.as_str(), bare.home, bare.thumbnail, bare.published, bare.live), ("https://a.com/1", None, None, None, Live::No));

        let picture = |url: &str, width: u32, height: u32| serde_json::json!({ "url": url, "width": width, "height": height });
        let full = read(serde_json::json!({
            "channel_url": "https://a.com/ana", "uploader": "Ana", "live_status": "is_upcoming", "timestamp": 1_415_620_800,
            // The last one is the largest, and the wide one is the banner of the channel.
            "thumbnails": [picture("small", 160, 90), picture("large", 1280, 720), picture("banner", 2560, 424)],
        }));
        assert_eq!((full.home.as_deref(), full.author.as_deref(), full.thumbnail.as_deref()), (Some("https://a.com/ana"), Some("Ana"), Some("large")));
        assert_eq!((full.published.as_deref(), full.live), (Some("2014-11-10"), Live::Upcoming));
        let live = read(serde_json::json!({ "live_status": "is_live", "upload_date": "20260304", "thumbnail": "own", "uploader_url": "https://a.com/bo" }));
        assert_eq!((live.published.as_deref(), live.live, live.thumbnail.as_deref(), live.home.as_deref()), (Some("2026-03-04"), Live::Now, Some("own"), Some("https://a.com/bo")));
    }

    #[test]
    fn a_plain_file_without_codecs_counts_as_video_with_sound() {
        let json = r#"{"title":"clip","ext":"mp4","format_id":"0","extractor_key":"Generic","webpage_url_domain":"example.com"}"#;
        let probe = parse(json, "https://example.com/clip.mp4").unwrap();
        assert_eq!(probe.pictures.len(), 1);
        assert!(probe.pictures[0].has_sound);
        assert_eq!(probe.site, "example.com");
    }

    #[test]
    fn a_list_of_one_is_a_video_and_a_longer_one_is_a_list() {
        let entry = r#"{"title":"a","webpage_url":"https://x.com/1","formats":[{"format_id":"0","ext":"mp4","vcodec":"avc1","acodec":"mp4a","height":720}]}"#;
        assert_eq!(parse(&format!(r#"{{"_type":"playlist","entries":[{entry}]}}"#), "u").unwrap().title, "a");
        let (_, list) = as_list(&format!(r#"{{"_type":"playlist","webpage_url":"https://x.com/1","entries":[{entry},{entry}]}}"#));
        // Both have the address of the page, so they need their place.
        assert_eq!((list.kind, list.entries[1].item, list.entries[1].url.as_str()), (ListKind::Page, Some(2), "https://x.com/1"));
        let there = super::read(r#"{"_type":"playlist","entries":[{"_type":"url","url":"https://youtu.be/a"}]}"#, "u", None).unwrap();
        assert!(matches!(there, Found::Elsewhere(there) if there == "https://youtu.be/a"));
    }

    fn as_list(json: &str) -> (Probe, List) {
        list_at("https://example.com/list", json)
    }

    fn list_at(url: &str, json: &str) -> (Probe, List) {
        match super::read(json, url, Some(2)).unwrap() {
            Found::List(probe, list) => (probe, list),
            other => panic!("{other:?} isn't a list"),
        }
    }

    #[test]
    fn a_list_isnt_a_channel_and_says_whose_it_is() {
        let entry = serde_json::json!({ "_type": "url", "url": "https://www.youtube.com/watch?v=1", "title": "1", "thumbnails": [{ "url": "first" }] });
        let list = |extractor: &str, id: &str, more: Value| {
            let mut info = serde_json::json!({ "_type": "playlist", "extractor_key": extractor, "id": id, "title": "Ana - Videos", "entries": [entry, entry] });
            info.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            info.to_string()
        };
        let kind = |url: &str, json: String| list_at(url, &json).1.kind;
        let ana = || serde_json::json!({ "channel": "Ana" });
        let here = "https://www.youtube.com/@ana";
        assert_eq!(kind(here, list("YoutubeTab", "UC1", ana())), ListKind::Channel);
        assert_eq!(kind(here, list("YoutubeTab", "UC1", serde_json::json!({ "channel_id": "UC1" }))), ListKind::Channel);
        for (url, extractor, id, more) in [
            (here, "Vimeo", "UC1", ana()),
            (here, "YoutubeTab", "PL1", ana()),
            (here, "YoutubeTab", "OL1", ana()),
            (here, "YoutubeTab", "UC1", serde_json::json!({})),
            ("https://www.youtube.com/playlist?list=UU1", "YoutubeTab", "UU1", ana()),
        ] {
            assert_eq!(kind(url, list(extractor, id, more)), ListKind::List, "{extractor} {id} at {url}");
        }

        let (probe, _) = list_at(here, &list("Youtube", "PL1", serde_json::json!({ "uploader": "Ana", "uploader_url": here })));
        assert_eq!((probe.id.as_str(), probe.site.as_str(), probe.title.as_str()), ("PL1", "YouTube", "Ana - Videos"));
        // Without a picture of its own it takes the one of its first video.
        assert_eq!((probe.author.as_deref(), probe.home.as_deref(), probe.thumbnail.as_deref()), (Some("Ana"), Some(here), Some("first")));
    }

    #[test]
    fn knows_the_codecs_by_the_names_that_each_site_gives_them() {
        let read = |formats: Value| parse(&serde_json::json!({ "title": "a", "formats": formats }).to_string(), "https://a.com/1").unwrap();
        let pictures = |name: &str| read(serde_json::json!([{ "format_id": "0", "vcodec": name, "height": 720 }])).pictures[0].codec;
        for (codec, names) in [
            (VideoCodec::H264, vec!["avc1.64001F", "h264"]),
            (VideoCodec::H265, vec!["hev1.1.6", "hvc1", "h265"]),
            (VideoCodec::Av1, vec!["av01.0.08M"]),
            (VideoCodec::Vp9, vec!["vp9", "vp09.00.51"]),
            (VideoCodec::Other, vec!["theora"]),
        ] {
            names.into_iter().for_each(|name| assert_eq!(pictures(name), codec, "{name}"));
        }
        let sounds = |name: Value, ext: &str| read(serde_json::json!([{ "format_id": "0", "vcodec": "none", "acodec": name, "ext": ext, "abr": 0 }])).sounds.remove(0);
        for (codec, names) in [
            (SoundCodec::Aac, vec!["mp4a.40.2", "aac"]),
            (SoundCodec::Opus, vec!["opus"]),
            (SoundCodec::Mp3, vec!["mp3"]),
            (SoundCodec::Ac3, vec!["ac-3", "ec-3"]),
            (SoundCodec::Other, vec!["vorbis"]),
        ] {
            names.into_iter().for_each(|name| assert_eq!(sounds(name.into(), "webm").codec, codec, "{name}"));
        }
        assert_eq!(["mp4", "m4a", "webm"].map(|ext| sounds(Value::Null, ext).codec), [SoundCodec::Aac, SoundCodec::Aac, SoundCodec::Other]);
        assert_eq!(sounds("opus".into(), "webm").kbps, None, "a zero is what a site writes when it doesn't know");
    }

    #[test]
    fn of_two_equal_pictures_it_takes_the_one_that_says_its_size() {
        let file = serde_json::json!({ "format_id": "file", "ext": "mp4", "vcodec": "avc1", "acodec": "none", "height": 720, "filesize": 100 });
        let stream = serde_json::json!({ "format_id": "stream", "ext": "mp4", "vcodec": "avc1", "acodec": "none", "height": 720, "filesize_approx": 900 });
        for formats in [[&file, &stream], [&stream, &file]] {
            let probe = parse(&serde_json::json!({ "title": "a", "formats": formats }).to_string(), "u").unwrap();
            assert_eq!(probe.pictures.iter().map(|one| (one.format.as_str(), one.bytes)).collect::<Vec<_>>(), [("file", Some(100))]);
        }
    }

    #[test]
    fn a_channel_joins_its_videos_shorts_and_lives() {
        let video = |id: &str| format!(r#"{{"_type":"url","url":"https://www.youtube.com/watch?v={id}","id":"{id}","title":"{id}","duration":60}}"#);
        let json = format!(
            r#"{{"_type":"playlist","extractor_key":"YoutubeTab","id":"@a","title":"A","channel":"A","webpage_url":"https://www.youtube.com/@a","entries":[
                {{"_type":"playlist","webpage_url":"https://www.youtube.com/@a/videos","entries":[{},{}]}},
                {{"_type":"playlist","webpage_url":"https://www.youtube.com/@a/shorts","entries":[{}]}},
                {{"_type":"playlist","webpage_url":"https://www.youtube.com/@a/streams","entries":[{}]}}]}}"#,
            video("1"),
            r#"{"_type":"url","url":"https://www.youtube.com/watch?v=2","id":"2","title":"2","availability":"subscriber_only"}"#,
            video("3"),
            video("4").replace(r#""title":"4""#, r#""title":"[Private video]""#)
        );
        let (probe, list) = as_list(&json);
        assert_eq!((probe.title.as_str(), list.kind, list.more), ("A", ListKind::Channel, true));
        let entries: Vec<_> = list.entries.iter().map(|one| (one.kind, one.closed)).collect();
        assert_eq!(entries, [(EntryKind::Video, false), (EntryKind::Video, true), (EntryKind::Short, false), (EntryKind::Live, true)]);
    }

    #[test]
    fn says_when_everything_is_protected() {
        let json = r#"{"title":"a","formats":[{"format_id":"0","vcodec":"avc1","has_drm":true}]}"#;
        assert_eq!(parse(json, "u").unwrap_err().kind, TroubleKind::Protected);
    }
}
