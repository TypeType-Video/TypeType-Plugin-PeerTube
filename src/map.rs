//! Turns PeerTube API objects into protocol objects. Every link stays on the instance that answered, so the server
//! routes it back to this plugin and the next call goes to the same instance.

use crate::api::{self, Actor, Image};
use crate::links;
use crate::protocol::{Channel, Comment, StreamFile, Streams, Subtitle, Video, VideoItem};

pub fn item(host: &str, v: &api::Video) -> VideoItem {
    let id = if v.short_uuid.is_empty() {
        &v.uuid
    } else {
        &v.short_uuid
    };
    let thumb = if v.preview_path.is_empty() {
        &v.thumbnail_path
    } else {
        &v.preview_path
    };
    let published = v.originally_published_at.as_deref().map(api::millis).filter(|&t| t > 0);
    VideoItem {
        url: links::video_url(host, id),
        title: v.name.clone(),
        thumbnail_url: links::absolute(host, thumb),
        uploader_name: name(&v.channel),
        uploader_url: actor_url(host, &v.channel, links::channel_url),
        uploader_avatar_url: avatar(host, &v.channel.avatars, 120),
        duration_seconds: if v.is_live { 0 } else { v.duration },
        view_count: v.views,
        published_at: published.unwrap_or_else(|| api::millis(&v.published_at)),
        is_live: v.is_live,
        short_description: v.truncated_description.clone().unwrap_or_default(),
    }
}

pub fn video(host: &str, v: &api::Video, captions: &[api::Caption]) -> Video {
    Video {
        item: item(host, v),
        description: v.description.clone().unwrap_or_default(),
        like_count: v.likes,
        dislike_count: v.dislikes,
        tags: v.tags.clone(),
        category: v.category.text(),
        license: v.licence.text(),
        streams: streams(v),
        subtitles: captions.iter().filter_map(|c| subtitle(host, c)).collect(),
    }
}

/// HLS when the instance transcoded it, plus the plain web files, best first, for players that cannot read HLS.
fn streams(v: &api::Video) -> Streams {
    let hls = v
        .streaming_playlists
        .iter()
        .find(|p| p.kind == 1)
        .map(|p| p.playlist_url.clone());
    let mut files: Vec<StreamFile> = v
        .files
        .iter()
        .filter(|f| f.file_url.starts_with("https://"))
        .map(|f| {
            let (audio, video) = (f.has_audio.unwrap_or(true), f.has_video.unwrap_or(true));
            StreamFile {
                url: f.file_url.clone(),
                mime_type: if video { "video/mp4" } else { "audio/mp4" },
                kind: match (audio, video) {
                    (true, true) => "muxed",
                    (false, _) => "video",
                    (true, false) => "audio",
                },
                height: if video {
                    f.resolution.id.as_i64().unwrap_or(0)
                } else {
                    0
                },
                fps: f.fps,
                content_length: f.size,
            }
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.height));
    Streams {
        hls: hls.filter(|u| u.starts_with("https://")).unwrap_or_default(),
        files,
    }
}

fn subtitle(host: &str, c: &api::Caption) -> Option<Subtitle> {
    let url = if c.file_url.is_empty() {
        links::absolute(host, &c.caption_path)
    } else {
        c.file_url.clone()
    };
    let language = c.language.id.as_str()?.to_string();
    url.starts_with("https://").then(|| Subtitle {
        url,
        language,
        name: c.language.label.clone(),
        mime_type: "text/vtt",
        auto_generated: c.automatically_generated,
    })
}

pub fn channel(host: &str, a: &Actor, url: String, videos: Vec<VideoItem>, next: String) -> Channel {
    Channel {
        url,
        name: name(a),
        avatar_url: avatar(host, &a.avatars, 300),
        description: a.description.clone(),
        subscriber_count: a.followers_count,
        banner_url: avatar(host, &a.banners, 1920),
        videos,
        next_page: next,
    }
}

pub fn comment(host: &str, c: &api::CommentThread) -> Option<Comment> {
    if c.is_deleted {
        return None;
    }
    let author = c.account.as_ref()?;
    Some(Comment {
        id: c.id.to_string(),
        author_name: name(author),
        author_url: actor_url(host, author, links::account_url),
        author_avatar_url: avatar(host, &author.avatars, 48),
        text: c.text.clone(),
        published_at: api::millis(&c.created_at),
        reply_count: c.total_replies,
    })
}

fn name(a: &Actor) -> String {
    if a.display_name.is_empty() {
        a.name.clone()
    } else {
        a.display_name.clone()
    }
}

fn actor_url(host: &str, a: &Actor, url: fn(&str, &str) -> String) -> String {
    if a.name.is_empty() || a.host.is_empty() {
        return String::new();
    }
    url(host, &links::handle(&a.name, &a.host))
}

/// The image closest to the wanted width, served by the instance that answered.
fn avatar(host: &str, images: &[Image], width: i64) -> String {
    images
        .iter()
        .min_by_key(|i| (i.width - width).abs())
        .map(|i| {
            if i.path.is_empty() {
                i.file_url.clone()
            } else {
                links::absolute(host, &i.path)
            }
        })
        .filter(|u| u.starts_with("https://"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: &str = r#"{"uuid":"eed39096","shortUUID":"vuuK","name":"Talk","duration":390,"views":12,
        "likes":3,"publishedAt":"2026-11-16T16:08:38.645Z","isLive":false,"previewPath":"/lazy-static/previews/p.jpg",
        "truncatedDescription":"Short","description":"Long","category":{"id":15,"label":"Science"},
        "licence":{"id":1,"label":"Attribution"},"tags":["linux"],
        "channel":{"name":"ndwls","displayName":"Channel","host":"tube.example","avatars":[
            {"width":48,"path":"/a/48.png"},{"width":120,"path":"/a/120.png"}]},
        "files":[{"resolution":{"id":480,"label":"480p"},"fileUrl":"https://media.example/480.mp4","size":20,"fps":30},
            {"resolution":{"id":1080,"label":"1080p"},"fileUrl":"https://media.example/1080.mp4","size":35,"fps":30},
            {"resolution":{"id":0,"label":"Audio only"},"fileUrl":"https://media.example/a.mp4","hasVideo":false},
            {"resolution":{"id":720,"label":"720p"},"fileUrl":"http://media.example/720.mp4"}],
        "streamingPlaylists":[{"type":1,"playlistUrl":"https://media.example/master.m3u8"}]}"#;

    #[test]
    fn maps_a_video() {
        let v: api::Video = serde_json::from_str(VIDEO).unwrap();
        let caps: Vec<api::Caption> = serde_json::from_str(
            r#"[{"language":{"id":"de","label":"German"},"captionPath":"/c/de.vtt","automaticallyGenerated":true},
                {"language":{"id":"fr","label":"French"},"fileUrl":"http://x/fr.vtt"}]"#,
        )
        .unwrap();
        let out = video("framatube.org", &v, &caps);
        assert_eq!(out.item.url, "https://framatube.org/w/vuuK");
        assert_eq!(
            out.item.thumbnail_url,
            "https://framatube.org/lazy-static/previews/p.jpg"
        );
        assert_eq!(out.item.uploader_url, "https://framatube.org/c/ndwls@tube.example");
        assert_eq!(out.item.uploader_avatar_url, "https://framatube.org/a/120.png");
        assert_eq!(out.item.published_at, 1_794_845_318_645);
        assert_eq!(out.streams.hls, "https://media.example/master.m3u8");
        let heights: Vec<(i64, &str)> = out.streams.files.iter().map(|f| (f.height, f.kind)).collect();
        assert_eq!(heights, [(1080, "muxed"), (480, "muxed"), (0, "audio")]);
        assert_eq!(out.subtitles.len(), 1);
        assert_eq!(out.subtitles[0].url, "https://framatube.org/c/de.vtt");
        assert_eq!(out.category, "Science");
        let unset: api::Video = serde_json::from_str(
            r#"{"category":{"id":null,"label":"Unknown"},"licence":{"id":null,"label":"Unknown"}}"#,
        )
        .unwrap();
        let blank = video("framatube.org", &unset, &[]);
        assert_eq!((blank.category.as_str(), blank.license.as_str()), ("", ""));
    }

    #[test]
    fn skips_deleted_comments() {
        let c: api::CommentThread = serde_json::from_str(r#"{"id":7,"isDeleted":true,"text":""}"#).unwrap();
        assert!(comment("framatube.org", &c).is_none());
        let c: api::CommentThread = serde_json::from_str(
            r#"{"id":8,"text":"<p>Hi</p>","createdAt":"1970-01-01T00:00:01Z","totalReplies":2,
                "account":{"name":"bob","host":"tube.example","displayName":""}}"#,
        )
        .unwrap();
        let out = comment("framatube.org", &c).unwrap();
        assert_eq!(
            (out.author_name.as_str(), out.published_at, out.reply_count),
            ("bob", 1000, 2)
        );
        assert_eq!(out.author_url, "https://framatube.org/a/bob@tube.example");
    }
}
