//! A feed that podcast apps can subscribe to, with what you downloaded from a channel or with everything.

use crate::Core;
use crate::door::kind_of;
use crate::files::noon_of;
use crate::types::*;
use chrono::DateTime;
use std::path::Path;

/// The feed of one channel that you follow, or of the whole library when `id` is "all". None when there is no such channel.
pub fn write(core: &Core, id: &str, host: &str, key: &str) -> Option<String> {
    let follow = core.follows().into_iter().find(|follow| follow.id == id);
    if follow.is_none() && id != "all" {
        return None;
    }
    let mut items: Vec<Item> = core.library().into_iter().filter(|item| !item.missing && (id == "all" || item.follow.as_deref() == Some(id))).collect();
    items.sort_by_key(|item| std::cmp::Reverse(moment(item)));
    let title = follow.as_ref().map_or("My downloads", |follow| follow.title.as_str());
    let cover = follow.as_ref().and_then(|follow| follow.thumbnail.as_deref());
    let link = follow.as_ref().map_or(host, |follow| follow.url.as_str());
    Some(rss(title, link, cover, &items, host, key))
}

/// When a video came out, or when you downloaded it if the site didn't say.
fn moment(item: &Item) -> i64 {
    item.published.as_deref().and_then(noon_of).unwrap_or(item.finished as i64)
}

fn rss(title: &str, link: &str, cover: Option<&str>, items: &[Item], host: &str, key: &str) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\">\n<channel>\n");
    out += &format!("<title>{0}</title>\n<link>{1}</link>\n<description>{0}</description>\n", escape(title), escape(link));
    if let Some(cover) = cover {
        out += &format!("<itunes:image href=\"{}\"/>\n", escape(cover));
    }
    for item in items {
        let path = Path::new(&item.path);
        let ending = path.extension().map(|ending| ending.to_string_lossy().into_owned()).unwrap_or_default();
        let date = DateTime::from_timestamp(moment(item), 0).map(|date| date.to_rfc2822()).unwrap_or_default();
        out += &format!("<item>\n<title>{}</title>\n<guid isPermaLink=\"false\">{}</guid>\n<pubDate>{date}</pubDate>\n", escape(&item.title), escape(&item.id));
        out += &format!("<enclosure url=\"{host}/file/{}.{}?key={key}\" length=\"{}\" type=\"{}\"/>\n", escape(&item.id), escape(&ending), item.bytes, kind_of(path));
        if let Some(seconds) = item.duration {
            out += &format!("<itunes:duration>{}</itunes:duration>\n", seconds as u64);
        }
        if item.thumbnail.is_some() {
            out += &format!("<itunes:image href=\"{host}/cover/{}.jpg?key={key}\"/>\n", escape(&item.id));
        }
        out += "</item>\n";
    }
    out + "</channel>\n</rss>\n"
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_podcast_app_finds_the_file_and_the_day() {
        let json = serde_json::json!({ "id": "a1", "url": "", "site": "", "title": "Bread & butter", "author": null, "duration": 61.4, "thumbnail": null, "kind": "sound", "quality": "", "path": "/x/Bread.m4a", "files": [], "bytes": 900, "finished": 0, "published": "2026-05-01" });
        let feed = rss("Kitchen", "https://a.com", None, &[serde_json::from_value(json).unwrap()], "http://10.0.0.2:8765", "k");
        assert!(feed.contains("<title>Bread &amp; butter</title>"));
        assert!(feed.contains(r#"<enclosure url="http://10.0.0.2:8765/file/a1.m4a?key=k" length="900" type="audio/mp4"/>"#));
        assert!(feed.contains("<pubDate>Fri, 1 May 2026 12:00:00 +0000</pubDate>"), "{feed}");
        assert!(feed.contains("<itunes:duration>61</itunes:duration>"));
    }
}
