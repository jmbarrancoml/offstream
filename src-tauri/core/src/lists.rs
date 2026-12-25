//! Many links at once: from a text that you paste, or from a TXT, CSV, JSON or OPML file.

use crate::links;
use crate::types::*;

/// Finds the links in a text. Several lines without links count as a list of songs to search for.
pub fn from_text(text: &str) -> Option<List> {
    let mut entries: Vec<Entry> = vec![];
    for url in addresses(text) {
        if !entries.iter().any(|one| one.url == url) {
            entries.push(entry(url, links::address(url)));
        }
    }
    if entries.is_empty() {
        entries = songs(text)?.iter().map(|song| entry(&format!("https://music.youtube.com/search?q={}#songs", encode(song)), song)).collect();
    }
    Some(List { kind: ListKind::Links, url: String::new(), title: String::new(), entries, more: false })
}

fn entry(url: &str, title: &str) -> Entry {
    Entry { url: url.into(), item: None, id: String::new(), title: title.into(), author: None, duration: None, thumbnail: None, published: None, kind: EntryKind::Video, closed: false, had: false }
}

fn addresses(text: &str) -> Vec<&str> {
    let mut found = vec![];
    let mut rest = text;
    while let Some(at) = ["https://", "http://"].iter().filter_map(|start| rest.find(start)).min() {
        rest = &rest[at..];
        // A link ends at a comma, because commas separate the columns of a CSV.
        let end = rest.find(|char: char| char.is_whitespace() || matches!(char, '"' | '\'' | '<' | '>' | ',' | '|' | '\\' | ')' | ']' | '}')).unwrap_or(rest.len());
        let url = rest[..end].trim_end_matches(['.', ';']);
        if url.len() >= "http://a.b".len() {
            found.push(url);
        }
        rest = &rest[end.max(1)..];
    }
    found
}

/// Returns "Artist - Title" for each line. If the first line names the columns, as in an exported playlist, it uses them.
fn songs(text: &str) -> Option<Vec<String>> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let header = columns(lines.next()?);
    let find = |names: &[&str]| header.iter().position(|column| names.contains(&column.to_lowercase().as_str()));
    let songs: Vec<String> = match (find(&["track name", "title", "track", "name", "song"]), find(&["artist name(s)", "artist name", "artist", "artists"])) {
        (Some(title), Some(artist)) => lines.map(columns).filter_map(|row| Some(format!("{} - {}", row.get(artist)?, row.get(title)?))).collect(),
        _ => text.lines().map(str::trim).filter(|line| !line.is_empty()).map(String::from).collect(),
    };
    // Long lines aren't songs, and a single line is a normal search.
    (songs.len() > 1 && songs.iter().all(|song| song.chars().count() < 160)).then_some(songs)
}

/// The columns of one CSV line.
fn columns(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(char) = chars.next() {
        match char {
            '"' if quoted && chars.peek() == Some(&'"') => out.last_mut().expect("it has one").push(chars.next().expect("just seen")),
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            char => out.last_mut().expect("it has one").push(char),
        }
    }
    out.iter().map(|column| column.trim().to_string()).collect()
}

pub fn encode(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

/// The address and name of each channel in Google's subscriptions file, or in an OPML file from a feed reader.
pub fn subscriptions(text: &str) -> Vec<(String, String)> {
    let channel = |id: &str| format!("https://www.youtube.com/channel/{id}");
    if text.contains("<opml") {
        let value = |line: &str, name: &str| line.split_once(&format!("{name}=\"")).and_then(|(_, rest)| rest.split_once('"')).map(|(value, _)| value.replace("&amp;", "&"));
        return text
            .split("<outline")
            .filter_map(|line| {
                let feed = value(line, "xmlUrl")?;
                let id = feed.split_once("channel_id=")?.1.split('&').next()?.to_string();
                Some((channel(&id), value(line, "title").or_else(|| value(line, "text")).unwrap_or(id)))
            })
            .collect();
    }
    text.lines()
        .map(columns)
        .filter(|row| row.len() >= 3 && row[0].starts_with("UC"))
        .map(|row| (channel(&row[0]), row[2].clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(text: &str) -> Vec<String> {
        from_text(text).unwrap().entries.into_iter().map(|one| one.url).collect()
    }

    #[test]
    fn finds_the_links_of_any_text_once() {
        assert_eq!(urls("Look: https://a.com/1, and\nhttps://b.com/2?x=1."), ["https://a.com/1", "https://b.com/2?x=1"]);
        assert_eq!(urls("name,link\nfilm,https://a.com/1,10\nfilm,https://a.com/1,10"), ["https://a.com/1"]);
        assert_eq!(urls(r#"[{"url":"https://a.com/1"},{"url":"http://b.com/ñ"}]"#), ["https://a.com/1", "http://b.com/ñ"]);
        assert_eq!(urls("https:// http://x http://t.co"), ["http://t.co"]);
    }

    #[test]
    fn a_list_of_songs_is_looked_for() {
        let list = from_text("Track Name,Artist Name(s),Album\n\"Hello, again\",Ana,One\nBye,Bo,Two\nMore,Cy,Three").unwrap();
        assert_eq!(list.entries[0].title, "Ana - Hello, again");
        assert_eq!(list.entries[0].url, "https://music.youtube.com/search?q=Ana%20-%20Hello%2C%20again#songs");
        // In a CSV, a quote inside a column is written twice.
        assert_eq!(columns(r#""The ""best"", live",Ana"#), [r#"The "best", live"#, "Ana"]);
        assert_eq!(from_text("Ana - Hello\nBo - Bye").unwrap().entries.len(), 2);
        assert!(from_text("just some words").is_none() && from_text("").is_none());
    }

    #[test]
    fn reads_your_subscriptions() {
        let csv = "Channel Id,Channel Url,Channel Title\nUC1,http://www.youtube.com/channel/UC1,Blender";
        let opml = r#"<opml><outline text="Blender" type="rss" xmlUrl="https://www.youtube.com/feeds/videos.xml?channel_id=UC1"/></opml>"#;
        for file in [csv, opml] {
            assert_eq!(subscriptions(file), [("https://www.youtube.com/channel/UC1".to_string(), "Blender".to_string())]);
        }
    }
}
