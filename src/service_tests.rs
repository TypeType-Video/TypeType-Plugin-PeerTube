use crate::protocol::{BAD_INPUT, NOT_FOUND, Report, UNAVAILABLE};
use crate::service::{Http, Service, hosts};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct Fake {
    answers: HashMap<String, Result<String, Report>>,
    asked: RefCell<Vec<String>>,
}

impl Http for Fake {
    fn get(&self, url: &str) -> Result<String, Report> {
        self.asked.borrow_mut().push(url.to_string());
        match self.answers.get(url) {
            Some(Ok(b)) => Ok(b.clone()),
            Some(Err(e)) => Err(Report::new(e.code, e.detail.clone())),
            None => Err(Report::new(NOT_FOUND, format!("{url}: HTTP 404"))),
        }
    }

    fn get_all(&self, urls: &[String], _: u32) -> Vec<Result<String, Report>> {
        urls.iter().map(|u| self.get(u)).collect()
    }
}

fn service(answers: &[(&str, Result<&str, &'static str>)]) -> Service<Fake> {
    let answers = answers
        .iter()
        .map(|(u, r)| (u.to_string(), r.map(str::to_string).map_err(|c| Report::new(c, "down"))))
        .collect();
    Service {
        http: Fake {
            answers,
            ..Fake::default()
        },
        instances: vec!["a.example".into(), "b.example".into()],
    }
}

fn videos(total: i64, ids: &[&str]) -> String {
    let data: Vec<String> = ids
        .iter()
        .map(|id| format!(r#"{{"uuid":"{id}","shortUUID":"{id}","name":"{id}"}}"#))
        .collect();
    format!(r#"{{"total":{total},"data":[{}]}}"#, data.join(","))
}

const SEARCH_A: &str = "https://a.example/api/v1/search/videos?search=caf%C3%A9%20talk&start=0&count=10&nsfw=false";
const SEARCH_B: &str = "https://b.example/api/v1/search/videos?search=caf%C3%A9%20talk&start=0&count=10&nsfw=false";

#[test]
fn search_interleaves_instances_and_drops_duplicates() {
    let a = videos(30, &["1", "2", "3"]);
    let b = videos(2, &["x", "2"]);
    let s = service(&[(SEARCH_A, Ok(&a)), (SEARCH_B, Ok(&b))]);
    let page = s.search("café talk", "").unwrap();
    let urls: Vec<&str> = page.items.iter().map(|i| i.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://a.example/w/1",
            "https://b.example/w/x",
            "https://a.example/w/2",
            "https://a.example/w/3"
        ]
    );
    assert_eq!(page.next_page, "10");
}

#[test]
fn search_survives_one_instance_down_but_not_all() {
    let a = videos(1, &["1"]);
    let s = service(&[(SEARCH_A, Ok(&a)), (SEARCH_B, Err(UNAVAILABLE))]);
    assert_eq!(s.search("café talk", "").unwrap().items.len(), 1);
    let s = service(&[(SEARCH_A, Err(UNAVAILABLE)), (SEARCH_B, Err(UNAVAILABLE))]);
    assert_eq!(s.search("café talk", "").unwrap_err().code, UNAVAILABLE);
    assert!(s.search("  ", "").unwrap().items.is_empty());
}

#[test]
fn links_outside_the_configured_instances_are_refused_without_a_request() {
    let s = service(&[]);
    for raw in [
        "https://evil.example/w/abc",
        "https://a.example/about",
        "http://a.example/w/abc",
    ] {
        assert_eq!(s.video(raw).unwrap_err().code, BAD_INPUT, "{raw}");
    }
    assert!(s.http.asked.borrow().is_empty());
    assert_eq!(s.resolve("https://a.example/c/news@b.example"), "channel");
    assert_eq!(s.resolve("https://a.example/w/abc"), "video");
    assert_eq!(s.resolve("https://evil.example/w/abc"), "unknown");
}

#[test]
fn a_video_without_any_source_is_unavailable() {
    let s = service(&[(
        "https://a.example/api/v1/videos/abc",
        Ok(r#"{"uuid":"abc","name":"x","files":[]}"#),
    )]);
    let err = s.video("https://a.example/w/abc").unwrap_err();
    assert_eq!(
        (err.code, err.detail.as_str()),
        (UNAVAILABLE, "the instance lists no playable file")
    );
    let missing = service(&[]).video("https://a.example/w/gone").unwrap_err();
    assert_eq!(missing.code, NOT_FOUND);
}

#[test]
fn channel_pages_follow_the_total() {
    let s = service(&[
        (
            "https://a.example/api/v1/video-channels/news@b.example",
            Ok(r#"{"name":"news","displayName":"News","host":"b.example"}"#),
        ),
        (
            "https://a.example/api/v1/video-channels/news@b.example/videos?start=20&count=20&sort=-publishedAt&nsfw=false",
            Ok(&videos(41, &["v"])),
        ),
    ]);
    let ch = s.channel("https://a.example/c/news@b.example/videos", "20").unwrap();
    assert_eq!(
        (ch.url.as_str(), ch.name.as_str(), ch.next_page.as_str()),
        ("https://a.example/c/news@b.example", "News", "40")
    );
    assert_eq!(ch.videos[0].url, "https://a.example/w/v");
}

#[test]
fn hosts_are_normalized() {
    let raw = [
        "https://Framatube.org/",
        "framatube.org",
        " tilvids.com ",
        "localhost",
        "a b.org",
        "http://x.org",
    ];
    let list: Vec<String> = raw.iter().map(|s| s.to_string()).collect();
    assert_eq!(hosts(&list), ["framatube.org", "tilvids.com", "x.org"]);
}

#[test]
fn null_fields_fall_back_to_defaults() {
    let body = r#"{"total":1,"data":[{"id":1,"text":"hi","createdAt":null,"account":{"name":"bob","host":"b.example",
        "displayName":null,"avatars":null}}]}"#;
    let s = service(&[(
        "https://a.example/api/v1/videos/abc/comment-threads?start=0&count=20&sort=-createdAt",
        Ok(body),
    )]);
    let page = s.comments("https://a.example/w/abc", "").unwrap();
    assert_eq!(
        (page.comments[0].author_name.as_str(), page.comments[0].published_at),
        ("bob", 0)
    );
}
