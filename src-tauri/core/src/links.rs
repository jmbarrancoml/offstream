//! What the app can tell from a link without opening it.

/// "https://www.youtube.com/@Blender" gives "youtube.com/@Blender".
pub fn address(url: &str) -> &str {
    let rest = url.trim().trim_start_matches("https://").trim_start_matches("http://");
    rest.strip_prefix("www.").unwrap_or(rest)
}

/// The site that a link opens. In "https://youtube.com:80@evil.com" that is "evil.com".
fn host(url: &str) -> &str {
    let whole = address(url).split(['/', '?', '#']).next().unwrap_or_default();
    let site = whole.rsplit('@').next().unwrap_or_default();
    site.split(':').next().unwrap_or_default()
}

/// Whether a link belongs to a site ("youtube.com", which also covers "music.youtube.com") or to a part of it ("youtube.com/@Blender").
pub fn is_at(url: &str, place: &str) -> bool {
    let place = address(place).trim_end_matches('/').to_lowercase();
    if place.is_empty() {
        return false;
    }
    if !place.contains('/') {
        let host = host(url).to_lowercase();
        return host == place || host.ends_with(&format!(".{place}"));
    }
    let url = address(url).to_lowercase();
    url.strip_prefix(&place).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']))
}

/// A key that two links to the same video share. The app uses it to know if you already have a video.
pub fn key(url: &str, id: &str, item: Option<u32>) -> String {
    if !id.is_empty() && ["youtube.com", "youtu.be"].iter().any(|site| is_at(url, site)) {
        return format!("youtube:{id}");
    }
    let clean = address(url).trim_end_matches('/');
    item.map_or(clean.into(), |item| format!("{clean}#{item}"))
}

/// The address of the list in "watch?v=…&list=…", which opens one video of it.
pub fn list_of(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    let value = |name: &str| query.split('&').find_map(|part| part.strip_prefix(name)?.strip_prefix('='));
    // The ones that start with RD are endless mixes made for you, and WL is your "watch later".
    let id = value("list").filter(|id| !id.starts_with("RD"))?;
    let one = value("v").is_some() || is_at(url, "youtu.be");
    (one && (is_at(url, "youtube.com") || is_at(url, "youtu.be"))).then(|| format!("https://www.youtube.com/playlist?list={id}"))
}

pub fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_belongs_to_its_site_and_to_its_channel() {
        assert!(is_at("https://www.youtube.com/watch?v=a", "youtube.com"));
        assert!(is_at("https://music.youtube.com/watch?v=a", "https://youtube.com/"));
        assert!(is_at("https://www.youtube.com/@Blender/videos", "youtube.com/@blender"));
        assert!(!is_at("https://www.youtube.com/@BlenderStudio", "youtube.com/@blender"));
        assert!(!is_at("https://notyoutube.com/a", "youtube.com") && !is_at("https://a.com", ""));
        // The app sends your account to the link's site, so a link must not pass for one of another site.
        assert!(!is_at("https://youtube.com:80@evil.com/a", "youtube.com") && !is_at("https://youtube.com@evil.com", "youtube.com"));
        assert!(!is_at("https://evil.com/youtube.com", "youtube.com") && is_at("https://youtube.com:443/a", "youtube.com"));
    }

    #[test]
    fn only_a_page_is_a_link() {
        assert!(is_web("https://a.com") && is_web("http://a.com"));
        for no in ["", "a.com", "file:///etc/passwd", "ftp://a.com", "javascript:alert(1)", "--exec https://a.com", " https://a.com"] {
            assert!(!is_web(no), "{no}");
        }
    }

    #[test]
    fn a_video_says_which_list_it_is_in() {
        assert_eq!(list_of("https://www.youtube.com/watch?v=a&list=PL1&index=2").as_deref(), Some("https://www.youtube.com/playlist?list=PL1"));
        assert_eq!(list_of("https://youtu.be/a?list=PL1").as_deref(), Some("https://www.youtube.com/playlist?list=PL1"));
        assert!(list_of("https://www.youtube.com/watch?v=a&list=RDa").is_none() && list_of("https://www.youtube.com/playlist?list=PL1").is_none());
    }

    #[test]
    fn two_links_to_a_video_have_one_key() {
        assert_eq!(key("https://www.youtube.com/shorts/abc", "abc", None), key("https://youtu.be/abc", "abc", None));
        assert_eq!(key("https://x.com/a/status/1", "9", Some(2)), "x.com/a/status/1#2");
    }
}
