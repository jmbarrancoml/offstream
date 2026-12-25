//! Cuts subtitles to a clip, because yt-dlp saves them for the whole video. It also turns them into text and lyrics.

use crate::types::Clip;

/// One subtitle, with its times in seconds.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Line {
    pub from: f64,
    pub to: f64,
    pub words: String,
}

pub fn lines(srt: &str) -> Vec<Line> {
    let read = |block: &str| {
        let (times, words) = block.trim().split_once('\n').and_then(|(first, rest)| if first.contains("-->") { Some((first, rest)) } else { rest.split_once('\n') })?;
        let (from, to) = times.split_once("-->")?;
        Some(Line { from: seconds(from)?, to: seconds(to)?, words: words.into() })
    };
    srt.replace("\r\n", "\n").split("\n\n").filter_map(read).collect()
}

pub fn write(lines: &[Line]) -> String {
    lines.iter().enumerate().map(|(at, line)| format!("{}\n{} --> {}\n{}\n\n", at + 1, stamp(line.from), stamp(line.to), line.words)).collect()
}

/// Keeps the subtitles inside the clip, with their times counted from its start.
pub fn cut(srt: &str, clip: Clip) -> String {
    let inside = lines(srt).into_iter().filter(|line| line.to > clip.from && line.from < clip.to);
    write(&inside.map(|line| Line { from: line.from.max(clip.from) - clip.from, to: line.to.min(clip.to) - clip.from, ..line }).collect::<Vec<_>>())
}

/// Removes repeated lines. Automatic subtitles show the previous line again above each new one.
fn once(lines: &[Line]) -> Vec<(f64, String)> {
    let mut out: Vec<(f64, String)> = vec![];
    for line in lines {
        for words in line.words.lines().map(plain).filter(|words| !words.is_empty()) {
            if !out.iter().rev().take(2).any(|(_, before)| *before == words) {
                out.push((line.from, words));
            }
        }
    }
    out
}

/// Removes the tags for colour and italics.
fn plain(words: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for char in words.chars() {
        match char {
            '<' => inside = true,
            '>' if inside => inside = false,
            char if !inside => out.push(char),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The transcript as plain text. A silence of more than three seconds starts a new paragraph.
pub fn to_text(lines: &[Line]) -> String {
    let mut out = String::new();
    let mut last = 0.0;
    for (from, words) in once(lines) {
        if !out.is_empty() {
            let quiet = lines.iter().filter(|line| line.to <= from).map(|line| line.to).fold(last, f64::max);
            out.push_str(if from - quiet > 3.0 { "\n\n" } else { " " });
        }
        last = from;
        out.push_str(&words);
    }
    out.push('\n');
    out
}

/// The lyrics as LRC, which music players show line by line.
pub fn to_lyrics(lines: &[Line], title: &str, artist: Option<&str>) -> String {
    let mut out = format!("[ti:{title}]\n");
    if let Some(artist) = artist {
        out.push_str(&format!("[ar:{artist}]\n"));
    }
    for (from, words) in once(lines) {
        let hundredths = (from * 100.0).round() as u64;
        out.push_str(&format!("[{:02}:{:02}.{:02}]{words}\n", hundredths / 6000, hundredths / 100 % 60, hundredths % 100));
    }
    out
}

/// "00:01:15,400" returns 75.4.
fn seconds(text: &str) -> Option<f64> {
    let clean = text.split_whitespace().next()?.replace(',', ".");
    clean.split(':').try_fold(0.0, |total, part| Some(total * 60.0 + part.parse::<f64>().ok()?))
}

fn stamp(seconds: f64) -> String {
    let ms = (seconds * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_says_each_sentence_once() {
        // YouTube's automatic subtitles look like this.
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nhello there\n\n2\n00:00:02,000 --> 00:00:04,000\nhello there\n<i>how are</i> you\n\n3\n00:00:09,000 --> 00:00:10,000\nfine\n";
        assert_eq!(to_text(&lines(srt)), "hello there how are you\n\nfine\n");
        assert_eq!(to_lyrics(&lines(srt), "Hi", Some("Ana")), "[ti:Hi]\n[ar:Ana]\n[00:01.00]hello there\n[00:02.00]how are you\n[00:09.00]fine\n");
    }

    #[test]
    fn only_the_marks_go_away() {
        assert_eq!(plain("5 > 3 and <b>that</b>  is all"), "5 > 3 and that is all");
    }

    #[test]
    fn a_clip_gets_its_own_lines_from_zero() {
        let srt = "1\n00:00:05,000 --> 00:00:08,000\nbefore\n\n2\n00:01:14,000 --> 00:01:17,500\ntwo\nlines\n\n3\n00:01:29,000 --> 00:01:40,000\nend\n\n4\n00:02:00,000 --> 00:02:01,000\nafter\n";
        let cut = cut(srt, Clip { from: 75.0, to: 90.0 });
        assert_eq!(cut, "1\n00:00:00,000 --> 00:00:02,500\ntwo\nlines\n\n2\n00:00:14,000 --> 00:00:15,000\nend\n\n");
    }
}
