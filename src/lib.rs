//! PeerTube for TypeType: search, videos, channels, comments and trending from the instances the admin chooses.

mod api;
mod links;
mod map;
pub mod protocol;
pub mod service;
#[cfg(test)]
mod service_tests;

#[cfg(target_arch = "wasm32")]
mod host;

#[cfg(target_arch = "wasm32")]
mod exports {
    use crate::host::{ServerHttp, instances};
    use crate::protocol::{Envelope, PageRequest, Resolved, SearchRequest, UrlRequest};
    use crate::service::Service;
    use extism_pdk::{FnResult, Json, plugin_fn};
    use serde_json::Value;

    fn service() -> Service<ServerHttp> {
        Service {
            http: ServerHttp,
            instances: instances(),
        }
    }

    #[plugin_fn]
    pub fn info() -> FnResult<Json<Envelope<Value>>> {
        Ok(Json(Envelope::Ok(crate::manifest())))
    }

    #[plugin_fn]
    pub fn resolve_url(Json(req): Json<UrlRequest>) -> FnResult<Json<Envelope<Resolved>>> {
        Ok(Json(Envelope::Ok(Resolved {
            kind: service().resolve(&req.url),
        })))
    }

    #[plugin_fn]
    pub fn search(Json(req): Json<SearchRequest>) -> FnResult<Json<Envelope<crate::protocol::SearchPage>>> {
        Ok(Json(service().search(&req.query, &req.page).into()))
    }

    #[plugin_fn]
    pub fn video(Json(req): Json<UrlRequest>) -> FnResult<Json<Envelope<crate::protocol::Video>>> {
        Ok(Json(service().video(&req.url).into()))
    }

    #[plugin_fn]
    pub fn channel(Json(req): Json<UrlRequest>) -> FnResult<Json<Envelope<crate::protocol::Channel>>> {
        Ok(Json(service().channel(&req.url, &req.page).into()))
    }

    #[plugin_fn]
    pub fn comments(Json(req): Json<UrlRequest>) -> FnResult<Json<Envelope<crate::protocol::CommentPage>>> {
        Ok(Json(service().comments(&req.url, &req.page).into()))
    }

    #[plugin_fn]
    pub fn trending(Json(req): Json<PageRequest>) -> FnResult<Json<Envelope<crate::protocol::SearchPage>>> {
        Ok(Json(service().trending(&req.page).into()))
    }
}

/// The manifest the server reads before it runs anything else. The instances setting also decides which hosts the
/// plugin may call and which links it owns; media comes from any instance a video was federated from.
pub fn manifest() -> serde_json::Value {
    serde_json::json!({
        "id": "video.typetype.peertube",
        "version": env!("CARGO_PKG_VERSION"),
        "api": 1,
        "name": "PeerTube",
        "description": "Videos, channels and comments from the PeerTube instances you choose, including what they federate.",
        "license": "AGPL-3.0-only",
        "homepage": "https://github.com/TypeType-Video/TypeType-Plugin-PeerTube",
        "capabilities": ["search", "video", "channel", "comments", "trending"],
        "network": {"fetch": ["setting:instances"], "media": ["*"], "urls": ["setting:instances"]},
        "settings": [{
            "key": "instances",
            "label": "Instances",
            "description": "Host names of the PeerTube instances to use, such as framatube.org. Each one also shows the videos it federates.",
            "type": "list",
            "default": ["framatube.org", "tilvids.com"]
        }],
        "tests": [
            {"function": "search", "input": {"query": "peertube"}, "nonEmpty": true},
            {"function": "trending", "input": {}, "nonEmpty": true}
        ]
    })
}
