//! The PeerTube service: which instance to ask, and how to merge the answers of several instances.

use crate::api::{self, Actor, List};
use crate::links::{self, Link, Target};
use crate::map;
use crate::protocol::{BAD_INPUT, Channel, CommentPage, Report, SearchPage, UNAVAILABLE, Video, VideoItem};
use serde::de::DeserializeOwned;
use serde_json::Value;

pub trait Http {
    fn get(&self, url: &str) -> Result<String, Report>;
    /// Sends every request at once; a source slower than `timeout_ms` fails alone.
    fn get_all(&self, urls: &[String], timeout_ms: u32) -> Vec<Result<String, Report>>;
}

const PAGE: usize = 20;
/// The server sends at most 8 requests at once; a search or trending page asks each instance once.
const MAX_INSTANCES: usize = 8;
/// An instance slower than this is left out of a merged page rather than holding the others back.
const MERGE_TIMEOUT_MS: u32 = 6000;

pub struct Service<H: Http> {
    pub http: H,
    pub instances: Vec<String>,
}

impl<H: Http> Service<H> {
    pub fn resolve(&self, raw: &str) -> &'static str {
        match self.link(raw).map(|l| l.target) {
            Ok(Target::Video(_)) => "video",
            Ok(Target::Channel(_) | Target::Account(_)) => "channel",
            Err(_) => "unknown",
        }
    }

    pub fn search(&self, query: &str, page: &str) -> Result<SearchPage, Report> {
        if query.trim().is_empty() {
            return Ok(SearchPage::default());
        }
        let q = encode(query.trim());
        self.merged(page, |host, start, count| {
            format!("https://{host}/api/v1/search/videos?search={q}&start={start}&count={count}&nsfw=false")
        })
    }

    pub fn trending(&self, page: &str) -> Result<SearchPage, Report> {
        self.merged(page, |host, start, count| {
            format!("https://{host}/api/v1/videos?sort=-trending&start={start}&count={count}&nsfw=false")
        })
    }

    pub fn video(&self, raw: &str) -> Result<Video, Report> {
        let (host, id) = self.video_link(raw)?;
        let v: api::Video = self.json(&format!("https://{host}/api/v1/videos/{id}"))?;
        let captions: List<api::Caption> = self
            .json(&format!("https://{host}/api/v1/videos/{id}/captions"))
            .unwrap_or_default();
        let out = map::video(&host, &v, &captions.data);
        if out.streams.hls.is_empty() && out.streams.files.is_empty() {
            let why = if v.is_live {
                "the live has not started"
            } else {
                "the instance lists no playable file"
            };
            return Err(Report::new(UNAVAILABLE, why));
        }
        Ok(out)
    }

    pub fn channel(&self, raw: &str, page: &str) -> Result<Channel, Report> {
        let link = self.link(raw)?;
        let (kind, handle, url) = match &link.target {
            Target::Channel(h) => ("video-channels", h, links::channel_url(&link.host, h)),
            Target::Account(h) => ("accounts", h, links::account_url(&link.host, h)),
            Target::Video(_) => return Err(Report::new(BAD_INPUT, format!("{raw} is a video, not a channel"))),
        };
        let host = &link.host;
        let actor: Actor = self.json(&format!("https://{host}/api/v1/{kind}/{handle}"))?;
        let start = offset(page);
        let list: List<api::Video> = self.json(&format!(
            "https://{host}/api/v1/{kind}/{handle}/videos?start={start}&count={PAGE}&sort=-publishedAt&nsfw=false"
        ))?;
        let next = next_page(start, PAGE, list.total);
        let videos = list.data.iter().map(|v| map::item(host, v)).collect();
        Ok(map::channel(host, &actor, url, videos, next))
    }

    pub fn comments(&self, raw: &str, page: &str) -> Result<CommentPage, Report> {
        let (host, id) = self.video_link(raw)?;
        let start = offset(page);
        let list: List<api::CommentThread> = self.json(&format!(
            "https://{host}/api/v1/videos/{id}/comment-threads?start={start}&count={PAGE}&sort=-createdAt"
        ))?;
        Ok(CommentPage {
            comments: list.data.iter().filter_map(|c| map::comment(&host, c)).collect(),
            next_page: next_page(start, PAGE, list.total),
            disabled: false,
        })
    }

    /// Asks every instance for the same page and interleaves the answers, so no instance hides the others. A
    /// video several instances know appears once. It fails only when every instance failed.
    fn merged(&self, page: &str, url: impl Fn(&str, usize, usize) -> String) -> Result<SearchPage, Report> {
        let hosts: Vec<&String> = self.instances.iter().take(MAX_INSTANCES).collect();
        if hosts.is_empty() {
            return Err(Report::new(BAD_INPUT, "no instance configured"));
        }
        let start = offset(page);
        let count = PAGE.div_ceil(hosts.len()).max(5);
        let mut lists = Vec::new();
        let mut first_err = None;
        let mut more = false;
        let urls: Vec<String> = hosts.iter().map(|h| url(h, start, count)).collect();
        let bodies = self.http.get_all(&urls, MERGE_TIMEOUT_MS);
        for ((host, url), body) in hosts.into_iter().zip(&urls).zip(bodies) {
            match body.and_then(|b| parse::<List<api::Video>>(url, &b)) {
                Ok(l) => {
                    more |= !next_page(start, count, l.total).is_empty();
                    lists.push((host, l.data));
                }
                Err(e) => first_err = first_err.or(Some(e)),
            }
        }
        if lists.is_empty() {
            return Err(first_err.unwrap_or_else(|| Report::new(UNAVAILABLE, "no instance answered")));
        }
        let mut items: Vec<VideoItem> = Vec::new();
        let mut seen = Vec::new();
        for i in 0..count {
            for (host, data) in &lists {
                if let Some(v) = data.get(i).filter(|v| !seen.contains(&v.uuid)) {
                    seen.push(v.uuid.clone());
                    items.push(map::item(host, v));
                }
            }
        }
        let next_page = if more {
            (start + count).to_string()
        } else {
            String::new()
        };
        Ok(SearchPage { items, next_page })
    }

    fn json<T: DeserializeOwned>(&self, url: &str) -> Result<T, Report> {
        parse(url, &self.http.get(url)?)
    }

    fn link(&self, raw: &str) -> Result<Link, Report> {
        let link = links::parse(raw).ok_or_else(|| Report::new(BAD_INPUT, format!("{raw} is not a PeerTube link")))?;
        if !self.instances.contains(&link.host) {
            return Err(Report::new(
                BAD_INPUT,
                format!("{} is not one of the configured instances", link.host),
            ));
        }
        Ok(link)
    }

    fn video_link(&self, raw: &str) -> Result<(String, String), Report> {
        match self.link(raw)? {
            Link {
                host,
                target: Target::Video(id),
            } => Ok((host, id)),
            _ => Err(Report::new(BAD_INPUT, format!("{raw} is not a video"))),
        }
    }
}

/// Normalizes what an admin typed as instances: `https://Example.org/` becomes `example.org`; duplicates and
/// anything that is not a host name are dropped.
pub fn hosts(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in list {
        let h = raw
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/');
        let h = h.to_ascii_lowercase();
        let valid = h.contains('.') && h.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        if valid && !out.contains(&h) {
            out.push(h);
        }
    }
    out
}

/// Reads an instance answer. PeerTube sends `null` for many empty fields; dropping them lets every field fall back
/// to its default instead of failing the whole page.
fn parse<T: DeserializeOwned>(url: &str, body: &str) -> Result<T, Report> {
    let bad = |e: serde_json::Error| Report::new(UNAVAILABLE, format!("{url}: not PeerTube JSON: {e}"));
    let mut value: Value = serde_json::from_str(body).map_err(bad)?;
    drop_nulls(&mut value);
    serde_json::from_value(value).map_err(bad)
}

fn drop_nulls(v: &mut Value) {
    match v {
        Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            map.values_mut().for_each(drop_nulls);
        }
        Value::Array(list) => list.iter_mut().for_each(drop_nulls),
        _ => {}
    }
}

fn offset(page: &str) -> usize {
    page.parse::<usize>().unwrap_or(0).min(10_000)
}

fn next_page(start: usize, count: usize, total: i64) -> String {
    if ((start + count) as i64) < total {
        (start + count).to_string()
    } else {
        String::new()
    }
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
