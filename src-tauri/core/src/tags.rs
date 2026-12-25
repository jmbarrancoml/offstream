//! Looks up a song in MusicBrainz. It only asks when someone presses the button.

use crate::lists::encode;
use crate::types::Tags;
use serde_json::Value;
use std::time::Duration;

/// "Artist - Song (Official Video) [4K]" gives the song and, when the title says it, who plays it.
fn parts(title: &str) -> (String, Option<String>) {
    let mut depth = 0;
    let bare: String = title
        .chars()
        .filter(|char| match char {
            '(' | '[' => {
                depth += 1;
                false
            }
            ')' | ']' => {
                depth = (depth - 1).max(0);
                false
            }
            _ => depth == 0,
        })
        .collect();
    match bare.split_once(" - ").or_else(|| bare.split_once(" – ")) {
        Some((artist, song)) if !artist.trim().is_empty() && !song.trim().is_empty() => (song.trim().into(), Some(artist.trim().into())),
        _ => (bare.trim().into(), None),
    }
}

/// A phrase for the search language of MusicBrainz.
fn phrase(text: &str) -> String {
    format!("\"{}\"", text.replace(['"', '\\'], " "))
}

fn read(answer: &Value) -> Option<Tags> {
    let song = answer["recordings"].as_array()?.iter().find(|one| one["score"].as_u64().unwrap_or(0) >= 80)?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let artist = song["artist-credit"].as_array().into_iter().flatten().map(|one| text(&one["name"]) + one["joinphrase"].as_str().unwrap_or_default()).collect();
    let release = &song["releases"][0];
    let year = [&song["first-release-date"], &release["date"]].iter().find_map(|date| date.as_str()?.get(..4)).unwrap_or_default().to_string();
    Some(Tags { title: text(&song["title"]), artist, album: text(&release["title"]), year, genre: text(&song["tags"][0]["name"]) })
}

/// Gives None when it has nothing like it.
pub fn find(title: &str, artist: &str) -> Result<Option<Tags>, String> {
    let (song, said) = parts(title);
    let artist = if artist.trim().is_empty() { said } else { Some(artist.trim().to_string()) };
    let query = match artist {
        Some(artist) => format!("recording:{} AND artist:{}", phrase(&song), phrase(&artist)),
        None => format!("recording:{}", phrase(&song)),
    };
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into();
    let mut answer = agent
        .get(format!("https://musicbrainz.org/ws/2/recording?fmt=json&limit=5&query={}", encode(&query)))
        .header("User-Agent", concat!("Offstream/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|error| error.to_string())?;
    let text = answer.body_mut().read_to_string().map_err(|error| error.to_string())?;
    Ok(read(&serde_json::from_str(&text).map_err(|error| error.to_string())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_title_of_a_video() {
        assert_eq!(parts("Nina Simone - Feeling Good (Official Video) [4K]"), ("Feeling Good".into(), Some("Nina Simone".into())));
        assert_eq!(parts("Feeling Good"), ("Feeling Good".into(), None));
        // With one of the two missing nobody knows which is which.
        for half in ["(Live) - Feeling Good", "Nina Simone - (Live)"] {
            assert_eq!(parts(half).1, None, "{half}");
        }
        assert_eq!(phrase("a \"b\""), "\"a  b \"");
    }

    #[test]
    fn takes_the_first_good_answer() {
        let answer = serde_json::json!({ "recordings": [
            { "score": 40, "title": "Other" },
            { "score": 98, "title": "Feeling Good", "first-release-date": "1965-06-01", "artist-credit": [{ "name": "Nina Simone", "joinphrase": " & " }, { "name": "Hal Mooney" }],
              "releases": [{ "title": "I Put a Spell on You", "date": "1990" }], "tags": [{ "name": "jazz" }] },
        ] });
        let tags = Tags { title: "Feeling Good".into(), artist: "Nina Simone & Hal Mooney".into(), album: "I Put a Spell on You".into(), year: "1965".into(), genre: "jazz".into() };
        assert_eq!(read(&answer), Some(tags));
        assert_eq!(read(&serde_json::json!({ "recordings": [] })), None);
    }
}
