//! PeerTube links: which instance, and which video, channel or account they point at.

#[derive(Debug, PartialEq)]
pub enum Target {
    Video(String),
    Channel(String),
    Account(String),
}

#[derive(Debug, PartialEq)]
pub struct Link {
    pub host: String,
    pub target: Target,
}

/// Parses the web links PeerTube shows: `/w/<id>`, `/videos/watch/<id>`, `/c/<handle>`, `/video-channels/<handle>`,
/// `/a/<handle>` and `/accounts/<handle>`, with any trailing page such as `/c/<handle>/videos`.
pub fn parse(raw: &str) -> Option<Link> {
    let rest = raw.trim().strip_prefix("https://")?;
    let rest = rest.split(['?', '#']).next()?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    if host.is_empty() || host.contains(['@', ':']) {
        return None;
    }
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let target = match parts.as_slice() {
        ["w", id, ..] | ["videos", "watch", id, ..] => Target::Video(clean(id)?),
        ["c", handle, ..] | ["video-channels", handle, ..] => Target::Channel(clean(handle)?),
        ["a", handle, ..] | ["accounts", handle, ..] => Target::Account(clean(handle)?),
        _ => return None,
    };
    Some(Link { host, target })
}

fn clean(part: &str) -> Option<String> {
    let ok = !part.is_empty()
        && part.len() <= 200
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@'));
    ok.then(|| part.to_string())
}

pub fn video_url(host: &str, id: &str) -> String {
    format!("https://{host}/w/{id}")
}

pub fn channel_url(host: &str, handle: &str) -> String {
    format!("https://{host}/c/{handle}")
}

pub fn account_url(host: &str, handle: &str) -> String {
    format!("https://{host}/a/{handle}")
}

/// The handle PeerTube accepts for an actor on any instance: `name@host`.
pub fn handle(name: &str, host: &str) -> String {
    format!("{name}@{host}")
}

/// Turns a path the instance returned into a full link on that instance; full https links are kept.
pub fn absolute(host: &str, path: &str) -> String {
    if path.starts_with("https://") {
        path.to_string()
    } else if path.starts_with('/') {
        format!("https://{host}{path}")
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_link_form() {
        let cases = [
            (
                "https://framatube.org/w/vuuKwyd34zz57Ggob5iF6C",
                Target::Video("vuuKwyd34zz57Ggob5iF6C".into()),
            ),
            (
                "https://Framatube.org/videos/watch/eed39096-d6ff?start=10",
                Target::Video("eed39096-d6ff".into()),
            ),
            (
                "https://framatube.org/c/ndwls@tube.tchncs.de/videos",
                Target::Channel("ndwls@tube.tchncs.de".into()),
            ),
            (
                "https://framatube.org/video-channels/news",
                Target::Channel("news".into()),
            ),
            (
                "https://framatube.org/a/someone@example.org",
                Target::Account("someone@example.org".into()),
            ),
            (
                "https://framatube.org/accounts/someone#top",
                Target::Account("someone".into()),
            ),
        ];
        for (raw, want) in cases {
            let link = parse(raw).unwrap_or_else(|| panic!("{raw}"));
            assert_eq!(link.host, "framatube.org");
            assert_eq!(link.target, want, "{raw}");
        }
    }

    #[test]
    fn refuses_anything_else() {
        for raw in [
            "http://framatube.org/w/abc",
            "https://framatube.org/",
            "https://framatube.org/about",
            "https://user@framatube.org/w/abc",
            "https://framatube.org:8443/w/abc",
            "https://framatube.org/w/a%2Fb",
            "javascript:alert(1)",
        ] {
            assert_eq!(parse(raw), None, "{raw}");
        }
    }

    #[test]
    fn builds_links_on_the_instance() {
        assert_eq!(
            absolute("framatube.org", "/lazy-static/a.png"),
            "https://framatube.org/lazy-static/a.png"
        );
        assert_eq!(
            absolute("framatube.org", "https://cdn.example.org/a.png"),
            "https://cdn.example.org/a.png"
        );
        assert_eq!(absolute("framatube.org", "http://cdn.example.org/a.png"), "");
        assert_eq!(
            channel_url("framatube.org", &handle("news", "tube.example")),
            "https://framatube.org/c/news@tube.example"
        );
    }
}
