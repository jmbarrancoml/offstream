//! A window that opens a page yt-dlp can't read, and tells the app which videos the page loads.
//! The page can't call the app. It can only send the address of a video, and you decide whether to use it.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use ytdlp_core::links;

const ID: &str = "finder";
const SCHEME: &str = "offstream-found";

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Found {
    url: String,
    /// The page where it was. Many sites only give the video if you come from that page.
    page: String,
    title: String,
}

/// Reads the address that the page opens when it finds a video.
fn found(url: &Url) -> Option<Found> {
    let value = |name: &str| url.query_pairs().find(|(one, _)| one == name).map(|(_, value)| value.into_owned());
    let (url, page) = (value("url")?, value("page")?);
    let title = value("title").unwrap_or_default().chars().take(200).collect();
    (links::is_web(&url) && links::is_web(&page)).then_some(Found { url, page, title })
}

pub fn open(app: &AppHandle, link: &str) -> Result<(), String> {
    if !links::is_web(link) {
        return Err("That isn't a web link".into());
    }
    let url: Url = link.parse().map_err(|_| "That isn't a web link")?;
    if let Some(window) = app.get_webview_window(ID) {
        window.navigate(url).map_err(|error| error.to_string())?;
        return window.set_focus().map_err(|error| error.to_string());
    }
    let handle = app.clone();
    WebviewWindowBuilder::new(app, ID, WebviewUrl::External(url))
        .title(links::address(link))
        .inner_size(960.0, 680.0)
        .initialization_script_for_all_frames(include_str!("finder.js"))
        .on_navigation(move |to| {
            if to.scheme() == SCHEME {
                if let Some(found) = found(to) {
                    let _ = handle.emit_to("main", "found", found);
                }
                return false;
            }
            matches!(to.scheme(), "http" | "https" | "about" | "blob" | "data")
        })
        .build()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(ID) {
        let _ = window.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_can_only_say_web_addresses() {
        let read = |query: &str| found(&format!("{SCHEME}://video?{query}").parse().unwrap());
        let good = read("url=https%3A%2F%2Fa.test%2Fv.m3u8%3Fk%3D1&page=https%3A%2F%2Fb.test%2F&title=A").unwrap();
        assert_eq!((good.url.as_str(), good.page.as_str(), good.title.as_str()), ("https://a.test/v.m3u8?k=1", "https://b.test/", "A"));
        assert_eq!(read("url=file%3A%2F%2F%2Fetc%2Fpasswd&page=https%3A%2F%2Fb.test%2F"), None);
        assert_eq!(read("url=https%3A%2F%2Fa.test%2Fv.mp4&page=--exec"), None);
    }
}
