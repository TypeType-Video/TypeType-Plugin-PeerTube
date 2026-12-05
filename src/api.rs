//! The parts of the PeerTube REST API this plugin reads. Every field is optional so a newer or older instance that
//! drops one still parses.

use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct List<T> {
    pub total: i64,
    pub data: Vec<T>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Image {
    pub width: i64,
    pub path: String,
    pub file_url: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Actor {
    pub name: String,
    pub display_name: String,
    pub host: String,
    pub avatars: Vec<Image>,
    pub description: String,
    pub followers_count: i64,
    pub banners: Vec<Image>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Label {
    pub id: serde_json::Value,
    pub label: String,
}

impl Label {
    /// PeerTube names an unset category or licence "Unknown" with a null id: it is no value at all.
    pub fn text(&self) -> String {
        if self.id.is_null() {
            String::new()
        } else {
            self.label.clone()
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Video {
    pub uuid: String,
    #[serde(rename = "shortUUID")]
    pub short_uuid: String,
    pub name: String,
    pub duration: i64,
    pub views: i64,
    pub likes: i64,
    pub dislikes: i64,
    pub published_at: String,
    pub originally_published_at: Option<String>,
    pub is_live: bool,
    pub thumbnail_path: String,
    pub preview_path: String,
    pub truncated_description: Option<String>,
    pub description: Option<String>,
    pub channel: Actor,
    pub account: Actor,
    pub tags: Vec<String>,
    pub category: Label,
    pub licence: Label,
    pub files: Vec<File>,
    pub streaming_playlists: Vec<Playlist>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct File {
    pub resolution: Label,
    pub file_url: String,
    pub size: i64,
    pub fps: i64,
    pub has_audio: Option<bool>,
    pub has_video: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Playlist {
    #[serde(rename = "type")]
    pub kind: i64,
    pub playlist_url: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Caption {
    pub language: Label,
    pub caption_path: String,
    pub file_url: String,
    pub automatically_generated: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CommentThread {
    pub id: i64,
    pub text: String,
    pub is_deleted: bool,
    pub created_at: String,
    pub total_replies: i64,
    pub account: Option<Actor>,
}

/// Turns an RFC 3339 UTC time such as `2026-11-16T16:08:38.645Z` into Unix milliseconds; 0 when it does not parse.
pub fn millis(t: &str) -> i64 {
    let num = |a: usize, b: usize| t.get(a..b).and_then(|s| s.parse::<i64>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) =
        (num(0, 4), num(5, 7), num(8, 10), num(11, 13), num(14, 16), num(17, 19))
    else {
        return 0;
    };
    if !t.ends_with('Z') || !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return 0;
    }
    let ms = t.get(19..).and_then(|f| f.strip_prefix('.')).map_or(0, |f| {
        let digits: String = f
            .chars()
            .take_while(char::is_ascii_digit)
            .chain("000".chars())
            .take(3)
            .collect();
        digits.parse().unwrap_or(0)
    });
    let (y, m) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    ((days * 24 + h) * 60 + mi) * 60_000 + s * 1000 + ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_peertube_times() {
        assert_eq!(millis("1970-01-01T00:00:00Z"), 0);
        assert_eq!(millis("2026-11-16T16:08:38.645Z"), 1_794_845_318_645);
        assert_eq!(millis("2000-02-29T12:00:00.5Z"), 951_825_600_500);
        assert_eq!(millis("2026-11-16 16:08"), 0);
        assert_eq!(millis("2026-13-16T16:08:38Z"), 0);
    }
}
