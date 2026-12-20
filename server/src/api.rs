//! The addresses the page asks, and the page itself.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::stream::{select, Stream, StreamExt};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tokio_stream::wrappers::{BroadcastStream, WatchStream};
use url::Url;

use crate::auth::{self, Auth, Refusal};
use crate::bookmark;
use crate::desk::{Arrangement, Block, Desk, Widget};
use crate::live::Live;
use crate::store::Store;

const CONTENT_POLICY: &str = "default-src 'self'; img-src 'self' http: https:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

#[derive(RustEmbed)]
#[folder = "../frontend/dist"]
#[allow_missing = true]
struct Page;

const COOKIE: &str = "lus_desk_session";

pub struct App {
    live: Arc<Live>,
    auth: Auth,
    /// One save at a time.
    store: Mutex<Store>,
    /// For the pages of new bookmarks, which may send the visitor elsewhere.
    web: reqwest::Client,
}

impl App {
    pub fn new(live: Arc<Live>, auth: Auth, store: Store) -> reqwest::Result<Arc<Self>> {
        Ok(Arc::new(App {
            live,
            auth,
            store: Mutex::new(store),
            web: reqwest::Client::builder().build()?,
        }))
    }

    fn signed_in(&self, headers: &HeaderMap) -> bool {
        let cookies = headers.get_all(header::COOKIE).iter();
        cookies
            .filter_map(|cookies| cookies.to_str().ok())
            .flat_map(|cookies| cookies.split(';'))
            .filter_map(|cookie| cookie.trim().split_once('='))
            .any(|(name, value)| name == COOKIE && self.auth.knows(value, Instant::now()))
    }

    /// Saves what `new` makes of the current desk, unless it changed after
    /// `revision`.
    async fn save(
        &self,
        revision: &str,
        new: impl FnOnce(&Desk, &Store) -> Result<Desk, String>,
    ) -> Response {
        let store = self.store.lock().await;
        let current = self.live.desk();
        let desk = new(&current, &store);
        // Also when the answer to a first request was lost and the page
        // repeats it: what it asks is already there.
        if desk
            .as_ref()
            .is_ok_and(|desk| desk.revision() == current.revision())
        {
            return StatusCode::NO_CONTENT.into_response();
        }
        if current.revision() != revision {
            return StatusCode::CONFLICT.into_response();
        }
        let desk = match desk {
            Ok(desk) => desk,
            Err(detail) => return problem(StatusCode::UNPROCESSABLE_ENTITY, detail),
        };
        if let Err(detail) = store.write(&desk) {
            tracing::error!(error = %detail, "[developer] The desk was not saved");
            return problem(StatusCode::INTERNAL_SERVER_ERROR, detail);
        }
        self.live.replace(desk);
        StatusCode::NO_CONTENT.into_response()
    }
}

fn problem(status: StatusCode, detail: String) -> Response {
    (status, Json(json!({"detail": detail}))).into_response()
}

/// `hosts` are the names the page may be opened with, beside this computer's
/// own. Without the check, a website could point its name at this server and
/// read the page from a visitor's browser.
pub fn router(app: Arc<App>, hosts: Vec<String>) -> Router {
    let hosts = Arc::new(hosts);
    let admin = Router::new()
        .route("/api/desk", put(save))
        .route("/api/versions", get(versions))
        .route("/api/versions/{time}/restore", post(restore))
        .route("/api/bookmark", post(propose))
        .route_layer(middleware::from_fn_with_state(app.clone(), admin_only));
    let login = Router::new()
        .route("/api/login", post(login))
        .route_layer(middleware::from_fn(same_origin));
    Router::new()
        .merge(admin)
        .merge(login)
        .route("/api/desk", get(desk))
        .route("/api/history", get(history))
        .route("/api/live", get(updates))
        .route("/api/{*rest}", get(StatusCode::NOT_FOUND))
        .with_state(app)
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

/// Cookies ignore the port, so a service next to this one could send a
/// visitor's session here: the `Origin` tells them apart.
fn from_this_page(headers: &HeaderMap) -> bool {
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let origin = text(header::ORIGIN).and_then(|origin| origin.split_once("://"));
    origin.is_some_and(|(_, host)| text(header::HOST) == Some(host))
}

async fn same_origin(request: Request, next: Next) -> Response {
    if !from_this_page(request.headers()) {
        tracing::warn!("[developer] Refused a request that another page sent");
        let detail = "the address in the browser is not the one that reached the server. A proxy in front of it must pass the Host header.";
        return problem(StatusCode::FORBIDDEN, detail.into());
    }
    next.run(request).await
}

async fn admin_only(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
    if !app.signed_in(request.headers()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    // A browser sends no Origin when a page reads its own server.
    if request.method().is_safe() {
        return next.run(request).await;
    }
    same_origin(request, next).await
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

async fn desk(State(app): State<Arc<App>>, headers: HeaderMap) -> Json<Value> {
    let desk = app.live.desk();
    let mut value = public(&desk);
    value["revision"] = json!(desk.revision());
    value["server"] = json!(app.live.hostname());
    value["editing"] = json!(match () {
        () if !app.auth.enabled() => "off",
        () if app.signed_in(&headers) => "open",
        () => "locked",
    });
    Json(value)
}

#[derive(Deserialize)]
struct Login {
    password: String,
}

async fn login(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(login): Json<Login>,
) -> Response {
    let session = match app.auth.login(&login.password, Instant::now()) {
        Ok(session) => session,
        Err(Refusal::Off) => {
            let detail = "there is no password on the server. Set LUS_DESK_PASSWORD.";
            return problem(StatusCode::FORBIDDEN, detail.into());
        }
        Err(Refusal::Wrong { left }) => {
            return (StatusCode::UNAUTHORIZED, Json(json!({"left": left}))).into_response()
        }
        Err(Refusal::Blocked { minutes }) => {
            let body = Json(json!({"minutes": minutes}));
            return (StatusCode::TOO_MANY_REQUESTS, body).into_response();
        }
    };
    let origin = headers.get(header::ORIGIN).map(HeaderValue::as_bytes);
    let secure = match origin {
        Some(origin) if origin.starts_with(b"https:") => "; Secure",
        _ => "",
    };
    let age = auth::SESSION.as_secs();
    let cookie =
        format!("{COOKIE}={session}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict{secure}");
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

#[derive(Deserialize)]
struct Save {
    revision: String,
    #[serde(flatten)]
    arrangement: Arrangement,
}

async fn save(State(app): State<Arc<App>>, save: Result<Json<Save>, JsonRejection>) -> Response {
    let Json(save) = match save {
        Ok(save) => save,
        Err(refused) => return problem(refused.status(), refused.body_text()),
    };
    app.save(&save.revision, |desk, _| desk.arranged(save.arrangement))
        .await
}

async fn versions(State(app): State<Arc<App>>) -> Response {
    match app.store.lock().await.versions() {
        Ok(times) => Json(times).into_response(),
        Err(error) => problem(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

#[derive(Deserialize)]
struct Restore {
    revision: String,
}

async fn restore(
    State(app): State<Arc<App>>,
    Path(time): Path<u64>,
    Json(restore): Json<Restore>,
) -> Response {
    app.save(&restore.revision, |_, store| store.read_version(time))
        .await
}

#[derive(Deserialize)]
struct Bookmark {
    link: Url,
}

async fn propose(State(app): State<Arc<App>>, Json(new): Json<Bookmark>) -> Response {
    if !matches!(new.link.scheme(), "http" | "https") {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    Json(bookmark::propose(&app.web, new.link).await).into_response()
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

async fn history(State(app): State<Arc<App>>) -> Response {
    match app.live.history() {
        Ok(text) => ([(header::CONTENT_TYPE, "application/json")], text).into_response(),
        Err(error) => {
            tracing::error!(%error, "[developer] The history cannot be written as JSON");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn updates(
    State(app): State<Arc<App>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let (state, samples) = app.live.watch();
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

    const PASSWORD: &str = "a test password";

    fn app() -> Router {
        app_in("/proc/nothing".into(), Some(PASSWORD.into()))
    }

    fn app_in(folder: std::path::PathBuf, password: Option<String>) -> Router {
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
        let app = App::new(live, Auth::new(password), Store::new(folder)).expect("app");
        router(app, vec!["desk.example:8446".into()])
    }

    /// Sends JSON as the page on `origin` would.
    async fn send(
        app: &Router,
        (method, path): (&str, &str),
        origin: &str,
        cookie: &str,
        body: &Value,
    ) -> Response {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "desk.example:8446")
            .header(header::ORIGIN, origin)
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("request");
        app.clone().oneshot(request).await.expect("response")
    }

    async fn body(response: Response) -> Value {
        let body = response.into_body().collect().await.expect("body");
        serde_json::from_slice(&body.to_bytes()).expect("json")
    }

    const PAGE: &str = "https://desk.example:8446";
    const LOGIN: (&str, &str) = ("POST", "/api/login");
    const SAVE: (&str, &str) = ("PUT", "/api/desk");

    async fn enter(app: &Router) -> String {
        let login = send(app, LOGIN, PAGE, "", &json!({"password": PASSWORD})).await;
        assert_eq!(login.status(), StatusCode::NO_CONTENT);
        let cookie = login.headers()[header::SET_COOKIE].to_str().expect("text");
        for part in ["HttpOnly", "SameSite=Strict", "Secure", "Max-Age=43200"] {
            assert!(cookie.contains(part), "{cookie}");
        }
        let session = cookie.split(';').next().expect("session");
        format!("other=1; {session}")
    }

    #[tokio::test]
    async fn saves_restores_and_stops_the_second_of_two_changes() {
        let folder = tempfile::tempdir().expect("folder");
        let app = app_in(folder.path().into(), Some(PASSWORD.into()));
        let cookie = enter(&app).await;
        let get = ("GET", "/api/desk");
        let read = async || body(send(&app, get, "", &cookie, &json!({})).await).await;
        let mut desk = read().await;
        assert_eq!(desk["editing"], "open");
        let first = desk["revision"].clone();

        for name in ["Nuova", "Terza"] {
            desk["pages"][0]["name"] = json!(name);
            let saved = send(&app, SAVE, PAGE, &cookie, &desk).await;
            assert_eq!(saved.status(), StatusCode::NO_CONTENT);
            let repeated = send(&app, SAVE, PAGE, &cookie, &desk).await;
            assert_eq!(repeated.status(), StatusCode::NO_CONTENT);
            let mut other = desk.clone();
            other["pages"][0]["name"] = json!("Altra");
            let late = send(&app, SAVE, PAGE, &cookie, &other).await;
            assert_eq!(late.status(), StatusCode::CONFLICT);
            desk = read().await;
            assert_eq!(desk["pages"][0]["name"], name);
        }
        assert_ne!(desk["revision"], first);
        let file = std::fs::read_to_string(folder.path().join("desk.json")).expect("file");
        assert!(file.contains("SECRET_KEY"), "the widgets stay whole");

        let versions = body(send(&app, ("GET", "/api/versions"), "", &cookie, &json!({})).await);
        let path = format!("/api/versions/{}/restore", versions.await[0]);
        let back = send(&app, ("POST", &path), PAGE, &cookie, &desk).await;
        assert_eq!(back.status(), StatusCode::NO_CONTENT);
        assert_eq!(read().await["pages"][0]["name"], "Nuova");

        desk = read().await;
        desk["pages"][0]["id"] = json!("not valid");
        let wrong = send(&app, SAVE, PAGE, &cookie, &desk).await;
        assert_eq!(wrong.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body(wrong).await["detail"]
            .as_str()
            .expect("text")
            .contains("not valid"));

        desk = read().await;
        desk["pages"][0]["groups"][0]["blocks"][0]["icon"] = json!("http://a b/");
        let wrong = send(&app, SAVE, PAGE, &cookie, &desk).await;
        assert_eq!(wrong.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body(wrong).await["detail"]
            .as_str()
            .expect("text")
            .contains("domain"));
    }

    #[tokio::test]
    async fn nobody_writes_without_a_session_or_from_another_page() {
        let app = app();
        let cookie = enter(&app).await;
        let empty = json!({"revision": "", "pages": [], "link": "http://127.0.0.1:1/"});
        for target in [
            SAVE,
            ("POST", "/api/versions/1/restore"),
            ("POST", "/api/bookmark"),
        ] {
            for (origin, cookie, status) in [
                (PAGE, "lus_desk_session=guess", StatusCode::UNAUTHORIZED),
                ("https://desk.example:8450", &cookie, StatusCode::FORBIDDEN),
                ("null", &cookie, StatusCode::FORBIDDEN),
            ] {
                let answer = send(&app, target, origin, cookie, &empty).await;
                assert_eq!(answer.status(), status, "{target:?} {origin}");
            }
        }
        let versions = send(&app, ("GET", "/api/versions"), "", "", &empty).await;
        assert_eq!(versions.status(), StatusCode::UNAUTHORIZED);
        let login = json!({"password": PASSWORD});
        let other = send(&app, LOGIN, "https://desk.example:8450", "", &login).await;
        assert_eq!(other.status(), StatusCode::FORBIDDEN);
        let detail = body(other).await["detail"].to_string();
        assert!(detail.contains("Host"), "{detail}");
    }

    #[tokio::test]
    async fn says_why_the_password_is_not_accepted() {
        let wrong = json!({"password": "wrong"});
        let app = app();
        assert_eq!(
            body(ask("/api/desk", "localhost").await).await["editing"],
            "locked"
        );
        let answer = send(&app, LOGIN, PAGE, "", &wrong).await;
        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(body(answer).await["left"], 4);
        for _ in 0..3 {
            send(&app, LOGIN, PAGE, "", &wrong).await;
        }
        let answer = send(&app, LOGIN, PAGE, "", &wrong).await;
        assert_eq!(answer.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body(answer).await["minutes"], 15);

        let off = app_in("/proc/nothing".into(), None);
        let answer = send(&off, LOGIN, PAGE, "", &json!({"password": ""})).await;
        assert_eq!(answer.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn says_when_the_file_cannot_be_written() {
        let app = app();
        let cookie = enter(&app).await;
        let mut desk = body(ask("/api/desk", "localhost").await).await;
        desk["pages"] = json!([]);
        let answer = send(&app, SAVE, PAGE, &cookie, &desk).await;
        assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(body(answer).await["detail"]
            .as_str()
            .expect("text")
            .contains("permission"));
    }

    #[tokio::test]
    async fn proposes_only_for_addresses_of_the_web() {
        let app = app();
        let cookie = enter(&app).await;
        let target = ("POST", "/api/bookmark");
        let file = json!({"link": "file:///etc/passwd"});
        let answer = send(&app, target, PAGE, &cookie, &file).await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let silent = json!({"link": "http://127.0.0.1:1/"});
        let answer = send(&app, target, PAGE, &cookie, &silent).await;
        assert_eq!(body(answer).await, json!({"name": null, "icon": null}));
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
