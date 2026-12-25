//! Turns yt-dlp's error messages into the kinds of trouble that the app can explain.

use crate::types::{Trouble, TroubleKind};
use TroubleKind::*;

/// The first line that matches wins, so the precise ones go before the broad ones.
const KNOWN: &[(&str, TroubleKind)] = &[
    ("not a bot", Bot),
    ("captcha", Bot),
    // Only these two mean the whole video. yt-dlp also warns when it skips some formats with DRM and the rest work.
    ("known to use drm", Protected),
    ("video is drm protected", Protected),
    ("--video-password", Password),
    ("protected by a password", Password),
    ("no video could be found in this tweet", Photos),
    ("there is no video in this post", Photos),
    ("members-only", Members),
    ("join this channel", Members),
    ("available to this channel's members", Members),
    ("music premium members", Members),
    ("confirm your age", Age),
    ("age-restricted", Age),
    ("inappropriate for some users", Age),
    ("private video", Private),
    ("this video is private", Private),
    ("in your country", Region),
    ("from your location", Region),
    ("geo restrict", Region),
    ("geo-restrict", Region),
    ("premieres in", Upcoming),
    ("will begin in", Upcoming),
    ("this live event", Upcoming),
    // Safari keeps its cookies where only apps with Full Disk Access can read.
    ("com.apple.safari", Cookies),
    ("cookies database", Cookies),
    ("could not copy", Cookies),
    ("failed to decrypt", Cookies),
    ("no space left", Space),
    ("errno 28", Space),
    ("permission denied", Folder),
    ("read-only file system", Folder),
    ("operation not permitted", Folder),
    ("requested format is not available", Format),
    ("no video formats found", Gone),
    ("video unavailable", Gone),
    ("has been removed", Gone),
    ("no longer available", Gone),
    ("account associated with this video has been terminated", Gone),
    ("http error 404", Gone),
    ("http error 410", Gone),
    ("http error 429", SlowDown),
    ("too many requests", SlowDown),
    ("rate-limit", SlowDown),
    ("login required", Login),
    ("log in", Login),
    ("logged-in", Login),
    ("logged in", Login),
    ("sign in", Login),
    ("http error 401", Login),
    ("registered users", Login),
    // yt-dlp adds this advice to any error that signing in would fix.
    ("use --cookies", Login),
    ("failed to resolve", Offline),
    ("nodename nor servname", Offline),
    ("name or service not known", Offline),
    ("network is unreachable", Offline),
    ("no route to host", Offline),
    ("internet connection appears to be offline", Offline),
    ("connection refused", Offline),
    ("connection reset", Offline),
    ("timed out", Offline),
    ("http error 403", Blocked),
    ("forbidden", Blocked),
    ("unable to extract", Blocked),
    ("nsig extraction failed", Blocked),
    ("unsupported url", Unsupported),
    ("no suitable extractor", Unsupported),
];

pub fn read(stderr: &str) -> Trouble {
    let errors: Vec<&str> = stderr.lines().filter(|line| line.starts_with("ERROR")).collect();
    // Without an ERROR line, the end of the output is the best clue.
    let detail = if errors.is_empty() { stderr.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n") } else { errors.join("\n") };
    let low = detail.to_lowercase();
    let kind = KNOWN.iter().find(|(words, _)| low.contains(words)).map_or(Unknown, |(_, kind)| *kind);
    Trouble::new(kind, detail.trim())
}

/// Seconds to wait before trying again without asking, or None when only you can fix it.
pub fn wait_before(kind: TroubleKind, tries: u32) -> Option<f64> {
    let waits: &[f64] = match kind {
        SlowDown => &[60.0, 300.0, 900.0],
        Offline => &[10.0, 30.0, 120.0, 300.0],
        Blocked | Unknown => &[15.0, 60.0],
        _ => &[],
    };
    waits.get(tries as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_usual_complaints() {
        let cases = [
            ("ERROR: [youtube] abc: Sign in to confirm you’re not a bot. Use --cookies-from-browser", Bot),
            ("ERROR: [youtube] abc: Sign in to confirm your age. This video may be inappropriate for some users.", Age),
            ("ERROR: [youtube] abc: Private video. Sign in if you've been granted access to this video", Private),
            ("ERROR: [youtube] abc: Join this channel to get access to members-only content", Members),
            ("ERROR: [youtube] abc: Video unavailable. This video is not available in your country", Region),
            ("ERROR: [youtube] abc: Video unavailable. This video has been removed by the uploader", Gone),
            ("ERROR: unable to download video data: HTTP Error 403: Forbidden", Blocked),
            ("ERROR: Unable to download video subtitles for 'en': HTTP Error 429: Too Many Requests", SlowDown),
            ("ERROR: [DRM] The requested site is known to use DRM protection.", Protected),
            ("ERROR: [vimeo] abc: This video is DRM protected", Protected),
            ("ERROR: [vimeo] 1: This video is protected by a password, use the --video-password option", Password),
            ("ERROR: [twitter] 1: No video could be found in this tweet", Photos),
            ("ERROR: [youtube] abc: Some tv client https formats have been skipped as they are DRM protected.", Unknown),
            ("ERROR: [Instagram] abc: Requested content is not available, rate-limit reached or login required", SlowDown),
            ("ERROR: [Reddit] abc: Account authentication is required. Use --cookies-from-browser or --cookies for the authentication", Login),
            ("ERROR: [youtube] abc: Requested format is not available. Use --list-formats", Format),
            ("ERROR: [generic] Unsupported URL: https://example.com", Unsupported),
            ("ERROR: [youtube] abc: Unable to download API page: [Errno 8] nodename nor servname provided", Offline),
            ("ERROR: unable to write data: [Errno 28] No space left on device", Space),
            ("ERROR: [Errno 1] Operation not permitted: '/Users/a/Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies'", Cookies),
            ("ERROR: something nobody has seen", Unknown),
        ];
        for (line, kind) in cases {
            assert_eq!(read(&format!("WARNING: noise about a login\n{line}\n")).kind, kind, "{line}");
        }
    }

    #[test]
    fn keeps_the_end_when_there_is_no_error_line() {
        assert_eq!(read("Traceback\n  File x\nMemoryError").detail, "Traceback\n  File x\nMemoryError");
    }

    #[test]
    fn stops_trying_after_a_while() {
        let waits = |kind| (0..).map_while(|tries| wait_before(kind, tries)).collect::<Vec<_>>();
        assert_eq!(waits(Offline), [10.0, 30.0, 120.0, 300.0]);
        // The wait is longer when the site asks you to slow down than when it refuses the download.
        assert_eq!(waits(SlowDown), [60.0, 300.0, 900.0]);
        assert_eq!(waits(Blocked), [15.0, 60.0]);
        assert_eq!(waits(Unknown), [15.0, 60.0]);
        assert!(waits(Private).is_empty());
    }
}
