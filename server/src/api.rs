//! The addresses the page asks, and the page itself.

use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::stream::{select, Stream, StreamExt};
use rust_embed::RustEmbed;
use serde_json::{json, Value};
use tokio_stream::wrappers::{BroadcastStream, WatchStream};

use crate::desk::{Block, Desk, Widget};
use crate::live::Live;

const CONTENT_POLICY: &str = "default-src 'self'; img-src 'self' http: https:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

#[derive(RustEmbed)]
#[folder = "../frontend/dist"]
#[allow_missing = true]
struct Page;

/// `hosts` are the names the page may be opened with, beside this computer's
/// own. Without the check, a website could point its name at this server and
/// read the page from a visitor's browser.
pub fn router(live: Arc<Live>, hosts: Vec<String>) -> Router {
    let hosts = Arc::new(hosts);
    Router::new()
        .route("/api/desk", get(desk))
        .route("/api/history", get(history))
        .route("/api/live", get(updates))
        .route("/api/{*rest}", get(StatusCode::NOT_FOUND))
        .with_state(live)
        .fallback(page)
        .layer(middleware::from_fn(secure_headers))
        .layer(middleware::from_fn_with_state(hosts, known_host))
}

async fn known_host(
    State(hosts): State<Arc<Vec<String>>>,
    request: Request,
    next: Next,
) -> Response {
    let asked = request
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .unwrap_or_default();
    let local = asked
        .parse::<axum::http::uri::Authority>()
        .is_ok_and(|a| matches!(a.host(), "localhost" | "127.0.0.1" | "[::1]"));
    if local || hosts.iter().any(|host| host == asked) {
        return next.run(request).await;
    }
    tracing::warn!(
        host = asked,
        "[developer] Refused a visit: add this host to LUS_DESK_HOSTS if it is yours"
    );
    let text = "Lu's Desk does not know this address. Add it to LUS_DESK_HOSTS, port included, and restart.\n";
    (StatusCode::MISDIRECTED_REQUEST, text).into_response()
}

async fn secure_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, CONTENT_POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn page(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some(file) = Page::get(path) else {
        if path == "index.html" {
            let text = "The page is not built. Run `npm ci && npm run build` in frontend/, then build the server again.\n";
            return (StatusCode::INTERNAL_SERVER_ERROR, text).into_response();
        }
        return StatusCode::NOT_FOUND.into_response();
    };
    // The names in assets/ change with their content.
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let kind = file.metadata.mimetype().to_string();
    let headers = [
        (header::CONTENT_TYPE, kind),
        (header::CACHE_CONTROL, cache.to_string()),
    ];
    (headers, file.data).into_response()
}

async fn desk(State(live): State<Arc<Live>>) -> Json<Value> {
    Json(public(&live.desk))
}

/// The desk without the addresses of the services and the names of their keys.
fn public(desk: &Desk) -> Value {
    let mut value = json!(desk);
    let blocks = value["pages"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(|page| page["groups"].as_array_mut())
        .flatten()
        .filter_map(|group| group["blocks"].as_array_mut())
        .flatten();
    for (block, shown) in desk.blocks().zip(blocks) {
        hide(block, shown);
    }
    value
}

fn hide(block: &Block, shown: &mut Value) {
    shown["container"] = json!(block.container.is_some());
    match block.widget {
        None | Some(Widget::Temperature { .. } | Widget::Network { .. }) => {}
        Some(_) => shown["widget"] = json!({"type": shown["widget"]["type"]}),
    }
}

async fn history(State(live): State<Arc<Live>>) -> Response {
    match live.history() {
        Ok(text) => ([(header::CONTENT_TYPE, "application/json")], text).into_response(),
        Err(error) => {
            tracing::error!(%error, "[developer] The history cannot be written as JSON");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn updates(
    State(live): State<Arc<Live>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let (state, samples) = live.watch();
    let state =
        WatchStream::new(state).map(|state| Event::default().event("state").json_data(state));
    // A page too slow to keep up misses a sample: the next one is enough.
    let samples = BroadcastStream::new(samples)
        .filter_map(|sample| async { sample.ok() })
        .map(|sample| Event::default().event("sample").json_data(sample));
    let events = select(state, samples.boxed()).filter_map(|event| async {
        event
            .inspect_err(|error| tracing::error!(%error, "[developer] An update was lost"))
            .ok()
            .map(Ok)
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::Services;
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn app() -> Router {
        let area = json!({"x": 0, "y": 0, "w": 4, "h": 1});
        let block = |id: &str, widget: Value| json!({"id": id, "name": id, "desktop": area, "phone": area, "container": "secret-name", "widget": widget});
        let text = json!({"version": 1, "pages": [{"id": "p", "name": "P", "groups": [{
            "id": "g", "name": "G", "desktop": area, "phone": area, "blocks": [
                block("immich", json!({"type": "immich", "url": "http://secret-address", "key": "SECRET_KEY"})),
                block("net", json!({"type": "network", "interface": "enp2s0"})),
            ],
        }]}]});
        let desk = Desk::parse(&text.to_string()).expect("desk");
        let http = reqwest::Client::new();
        let live = Live::new(desk, Services::new(http.clone(), |_| None), http, None);
        live.start(None);
        router(live, vec!["desk.example:8446".into()])
    }

    async fn ask(path: &str, host: &str) -> Response {
        let request = Request::get(path).header(header::HOST, host);
        let request = request.body(Body::empty()).expect("request");
        app().oneshot(request).await.expect("response")
    }

    #[tokio::test]
    async fn the_browser_never_gets_addresses_or_key_names() {
        let response = ask("/api/desk", "localhost:8080").await;
        let body = response.into_body().collect().await.expect("body");
        let text = String::from_utf8(body.to_bytes().to_vec()).expect("text");
        assert!(!text.to_lowercase().contains("secret"), "{text}");
        let desk: Value = serde_json::from_str(&text).expect("json");
        let blocks = &desk["pages"][0]["groups"][0]["blocks"];
        assert_eq!(blocks[0]["widget"], json!({"type": "immich"}));
        assert_eq!(blocks[0]["container"], true);
        assert_eq!(blocks[1]["widget"]["interface"], "enp2s0");
    }

    #[tokio::test]
    async fn only_known_hosts_open_the_page() {
        for (host, status) in [
            ("desk.example:8446", StatusCode::OK),
            ("127.0.0.1:8080", StatusCode::OK),
            ("[::1]:8080", StatusCode::OK),
            ("desk.example:8453", StatusCode::MISDIRECTED_REQUEST),
            ("localhost.evil.example", StatusCode::MISDIRECTED_REQUEST),
            ("", StatusCode::MISDIRECTED_REQUEST),
        ] {
            assert_eq!(ask("/api/history", host).await.status(), status, "{host}");
        }
    }

    #[tokio::test]
    async fn an_unknown_address_is_not_the_page() {
        for path in ["/api/nothing", "/nothing.js"] {
            let response = ask(path, "localhost").await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
            assert!(response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY));
        }
    }

    #[tokio::test]
    async fn an_open_page_gets_the_reading_of_a_service() {
        let mut body = ask("/api/live", "localhost").await.into_body();
        let mut text = String::new();
        while !text.contains("missing-key") {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(5), body.frame());
            let frame = frame.await.expect("in time").expect("open").expect("frame");
            text += &String::from_utf8_lossy(&frame.into_data().unwrap_or_default());
        }
        assert!(text.contains(r#""immich":{"problem":"missing-key","detail":"SECRET_KEY"}"#));
    }
}
