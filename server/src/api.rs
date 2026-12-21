//! The addresses the page asks, and the page itself.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Query, RawQuery, Request, State};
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

use crate::auth::{Auth, Refusal};
use crate::bookmark;
use crate::catalog;
use crate::desk::{Arrangement, Block, Desk, Widget};
use crate::gallery;
use crate::keys::Keys;
use crate::live::Live;
use crate::store::Store;

const CONTENT_POLICY: &str = "default-src 'self'; img-src 'self' http: https:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

#[derive(RustEmbed)]
#[folder = "../frontend/dist"]
#[allow_missing = true]
struct Page;

/// Not a cookie: a browser sends those to every port of this host.
const SESSION: &str = "x-lus-desk-session";

pub struct App {
    live: Arc<Live>,
    auth: Auth,
    /// One save at a time.
    store: Mutex<Store>,
    /// For the pages of new bookmarks, which may send the visitor elsewhere.
    web: reqwest::Client,
    keys: Arc<Keys>,
}

impl App {
    pub fn new(
        live: Arc<Live>,
        auth: Auth,
        store: Store,
        keys: Arc<Keys>,
    ) -> reqwest::Result<Arc<Self>> {
        Ok(Arc::new(App {
            live,
            auth,
            store: Mutex::new(store),
            web: reqwest::Client::builder().build()?,
            keys,
        }))
    }

    fn signed_in(&self, headers: &HeaderMap) -> bool {
        let session = headers.get(SESSION).and_then(|value| value.to_str().ok());
        session.is_some_and(|session| self.auth.knows(session, Instant::now()))
    }

    /// Saves what `new` makes of the current desk, unless it changed after
    /// `revision`. Answers with the revision of the saved desk, which the page
    /// sends with its next change.
    async fn save(&self, revision: &str, new: Arrangement) -> Response {
        let store = self.store.lock().await;
        let current = self.live.desk();
        // A widget of the gallery put on a page gets its settings from it.
        let mut offered = self.live.offered(&current);
        let mut known: HashSet<&str> = current
            .blocks()
            .chain(&current.hidden)
            .map(|b| b.id.as_str())
            .collect();
        known.extend(offered.iter().map(|b| b.id.as_str()));
        // After a restart the server has not offered anything yet. A new
        // bookmark also asks once: it has an id nobody knows.
        if !new.ids().all(|id| known.contains(id)) {
            offered = self.live.gallery();
        }
        let before: HashSet<&str> = current
            .blocks()
            .chain(&current.hidden)
            .map(|b| b.id.as_str())
            .collect();
        let mut base = (*current).clone();
        base.hidden.extend(offered);
        let desk = base.arranged(new).map(|mut desk| {
            // Only the gallery puts a new block straight among the hidden
            // ones: it stays there, out of desk.json, also when the server no
            // longer finds it.
            desk.hidden.retain(|b| before.contains(b.id.as_str()));
            desk
        });
        // Also when the answer to a first request was lost and the page
        // repeats it: what it asks is already there.
        if desk
            .as_ref()
            .is_ok_and(|desk| desk.revision() == current.revision())
        {
            return saved(&current);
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
        let answer = saved(&desk);
        self.live.replace(desk);
        answer
    }
}

fn saved(desk: &Desk) -> Response {
    Json(json!({"revision": desk.revision()})).into_response()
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
        .route("/api/bookmark", post(propose))
        .route("/api/widget", get(settings).put(connect))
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

/// Whether the browser sent this from a page of this server, port included.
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

/// With `?gallery`, which the edit mode asks, the widgets the server found wait
/// among the hidden blocks, and `services` lists the services the desk has none
/// of, with what their form asks.
async fn desk(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> Json<Value> {
    let desk = app.live.desk();
    let revision = desk.revision();
    let signed_in = app.signed_in(&headers);
    let mut shown = (*desk).clone();
    let gallery = signed_in && query.as_deref() == Some("gallery");
    if gallery {
        shown.hidden.extend(app.live.gallery());
    }
    let mut value = public(&shown);
    if gallery {
        value["services"] = json!(app.live.offers());
    }
    value["revision"] = json!(revision);
    value["server"] = json!(app.live.hostname());
    value["editing"] = json!(match () {
        () if !app.auth.enabled() => "off",
        () if signed_in => "open",
        () => "locked",
    });
    Json(value)
}

#[derive(Deserialize)]
struct Login {
    password: String,
}

async fn login(State(app): State<Arc<App>>, Json(login): Json<Login>) -> Response {
    match app.auth.login(&login.password, Instant::now()) {
        Ok(session) => Json(json!({"session": session})).into_response(),
        Err(Refusal::Off) => {
            let detail = "there is no password on the server. Set LUS_DESK_PASSWORD.";
            problem(StatusCode::FORBIDDEN, detail.into())
        }
        Err(Refusal::Wrong { left }) => {
            (StatusCode::UNAUTHORIZED, Json(json!({"left": left}))).into_response()
        }
        Err(Refusal::Blocked { minutes }) => {
            let body = Json(json!({"minutes": minutes}));
            (StatusCode::TOO_MANY_REQUESTS, body).into_response()
        }
    }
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
    app.save(&save.revision, save.arrangement).await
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

#[derive(Deserialize)]
struct Asked {
    id: String,
}

/// The address and settings of a block's service, for its form.
async fn settings(State(app): State<Arc<App>>, Query(asked): Query<Asked>) -> Response {
    let desk = app.live.desk();
    let block = desk.blocks().chain(&desk.hidden).find(|b| b.id == asked.id);
    match block.and_then(|b| catalog::current(b.widget.as_ref()?)) {
        Some(current) => Json(current).into_response(),
        None => problem(
            StatusCode::NOT_FOUND,
            "this block has no address to change here".into(),
        ),
    }
}

/// Longer than any key a service gives.
const LONGEST_SECRET: usize = 4096;

#[derive(Deserialize)]
struct Connect {
    revision: String,
    id: String,
    kind: String,
    url: Url,
    #[serde(default)]
    settings: HashMap<String, String>,
    /// Empty for a key that stays as it is.
    #[serde(default)]
    secrets: HashMap<String, String>,
}

/// Changes the address, settings and keys of a block's service, or makes a new
/// hidden block for one, for the page to put where it wants. Answers the new
/// revision and the block as the page sees it.
async fn connect(
    State(app): State<Arc<App>>,
    connect: Result<Json<Connect>, JsonRejection>,
) -> Response {
    let Json(connect) = match connect {
        Ok(connect) => connect,
        Err(refused) => return problem(refused.status(), refused.body_text()),
    };
    let Some(kind) = catalog::find(&connect.kind) else {
        return problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("no widget reads {}", connect.kind),
        );
    };
    if connect
        .secrets
        .values()
        .any(|secret| secret.len() > LONGEST_SECRET)
    {
        return problem(StatusCode::UNPROCESSABLE_ENTITY, "a key is too long".into());
    }
    let store = app.store.lock().await;
    let current = app.live.desk();
    if current.revision() != connect.revision {
        return StatusCode::CONFLICT.into_response();
    }
    let mut desk = (*current).clone();
    let existing = desk
        .pages
        .iter_mut()
        .flat_map(|page| &mut page.groups)
        .flat_map(|group| &mut group.blocks)
        .chain(&mut desk.hidden)
        .find(|b| b.id == connect.id);
    // A key of its own, so one in the environment under the old name does not
    // hide the new one.
    let keys: HashMap<String, String> = connect
        .secrets
        .iter()
        .filter(|(name, secret)| kind.secrets.contains(&name.as_str()) && !secret.trim().is_empty())
        .map(|(name, secret)| (name.clone(), secret.trim().to_string()))
        .collect();
    let names = keys
        .keys()
        .map(|name| (name.clone(), format!("{}-{name}", connect.id)))
        .collect();
    let before = existing.as_ref().and_then(|b| b.widget.as_ref());
    let widget = match catalog::widget(kind, before, &connect.url, &connect.settings, &names) {
        Ok(widget) => widget,
        Err(detail) => return problem(StatusCode::UNPROCESSABLE_ENTITY, detail),
    };
    match existing {
        Some(block) => block.widget = Some(widget),
        None => {
            let mut block = gallery::block(connect.id.clone(), kind.name, widget);
            block.icon = Url::parse(&kind.icon()).ok();
            desk.hidden.push(block);
        }
    }
    if let Err(detail) = desk.check() {
        return problem(StatusCode::UNPROCESSABLE_ENTITY, detail);
    }
    let rekeyed = !keys.is_empty();
    let secrets = keys
        .into_iter()
        .map(|(name, secret)| (format!("{}-{name}", connect.id), secret))
        .collect();
    if let Err(detail) = app.keys.add(secrets) {
        tracing::error!(error = %detail, "[developer] The keys were not saved");
        return problem(StatusCode::INTERNAL_SERVER_ERROR, detail);
    }
    if let Err(detail) = store.write(&desk) {
        tracing::error!(error = %detail, "[developer] The desk was not saved");
        return problem(StatusCode::INTERNAL_SERVER_ERROR, detail);
    }
    let block = desk
        .blocks()
        .chain(&desk.hidden)
        .find(|b| b.id == connect.id)
        .expect("the block was just saved");
    let mut shown = json!(block);
    hide(block, &mut shown);
    let answer = Json(json!({"revision": desk.revision(), "block": shown})).into_response();
    app.live.replace(desk);
    if rekeyed {
        app.live.reread(&connect.id);
    }
    answer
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
    let hidden = value["hidden"].as_array_mut().into_iter().flatten();
    for (block, shown) in desk.hidden.iter().zip(hidden) {
        hide(block, shown);
    }
    value
}

fn hide(block: &Block, shown: &mut Value) {
    shown["container"] = json!(block.container.is_some());
    match block.widget {
        // Their settings name nothing private.
        None | Some(Widget::Temperature { .. } | Widget::Network { .. } | Widget::Host { .. }) => {}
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
        app_with(folder, password, |_| None)
    }

    /// `settings` stands for the environment, as `Services` reads it.
    fn app_with(
        folder: std::path::PathBuf,
        password: Option<String>,
        settings: fn(&str) -> Option<String>,
    ) -> Router {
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
        let store = Store::new(folder);
        let keys = Arc::new(Keys::load(store.keys()).expect("keys"));
        let services = Services::new(http.clone(), settings).with_keys(keys.clone());
        let live = Live::new(desk, services, http, None);
        live.start(None);
        let app = App::new(live, Auth::new(password), store, keys).expect("app");
        router(app, vec!["desk.example:8446".into()])
    }

    /// Sends JSON as the page on `origin` would.
    async fn send(
        app: &Router,
        (method, path): (&str, &str),
        origin: &str,
        session: &str,
        body: &Value,
    ) -> Response {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "desk.example:8446")
            .header(header::ORIGIN, origin)
            .header(SESSION, session)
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
        assert_eq!(login.status(), StatusCode::OK);
        // The services on the other ports would receive a cookie.
        assert!(!login.headers().contains_key(header::SET_COOKIE));
        let body = body(login).await;
        body["session"].as_str().expect("text").into()
    }

    #[tokio::test]
    async fn a_block_left_out_is_hidden_whole_and_comes_back_whole() {
        let folder = tempfile::tempdir().expect("folder");
        let app = app_in(folder.path().into(), Some(PASSWORD.into()));
        let session = enter(&app).await;
        let get = ("GET", "/api/desk");
        let read = async || body(send(&app, get, "", &session, &json!({})).await).await;
        let file = || std::fs::read_to_string(folder.path().join("desk.json")).expect("file");

        let mut desk = read().await;
        let blocks = desk["pages"][0]["groups"][0]["blocks"].take();
        desk["pages"][0]["groups"][0]["blocks"] = json!([blocks[1]]);
        assert_eq!(
            send(&app, SAVE, PAGE, &session, &desk).await.status(),
            StatusCode::OK
        );
        assert!(
            file().contains("SECRET_KEY"),
            "the hidden widget stays whole"
        );
        let text = read().await.to_string();
        assert!(
            !text.contains("SECRET_KEY")
                && !text.contains("secret-address")
                && !text.contains("secret-name")
        );

        let mut desk = read().await;
        assert_eq!(desk["hidden"][0]["id"], "immich");
        let back = std::mem::replace(&mut desk["hidden"], json!([]))[0].clone();
        let shown = desk["pages"][0]["groups"][0]["blocks"]
            .as_array_mut()
            .expect("blocks");
        shown.push(back);
        assert_eq!(
            send(&app, SAVE, PAGE, &session, &desk).await.status(),
            StatusCode::OK
        );
        let saved = Desk::parse(&file()).expect("desk");
        assert!(saved.hidden.is_empty());
        let immich = saved
            .blocks()
            .find(|b| b.id == "immich")
            .expect("back on the page");
        assert!(json!(immich.widget).to_string().contains("SECRET_KEY"));
    }

    /// The host reader's file of the gallery test.
    fn gallery_host(name: &str) -> Option<String> {
        let path = std::env::temp_dir().join("lus-desk-api-gallery.json");
        (name == "LUS_DESK_HOST").then(|| path.to_string_lossy().into())
    }

    #[tokio::test]
    async fn the_gallery_offers_what_the_server_found_and_saves_only_what_is_placed() {
        let path = gallery_host("LUS_DESK_HOST").expect("path");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_secs();
        let facts = json!({"written": now, "updates": {"packages": 1, "firmware": null},
            "tailscale": {"devices": 2, "online": 1, "key_expiry": null}});
        std::fs::write(&path, facts.to_string()).expect("host file");
        let folder = tempfile::tempdir().expect("folder");
        let app = app_with(folder.path().into(), Some(PASSWORD.into()), gallery_host);
        let session = enter(&app).await;
        let (get, gallery) = (("GET", "/api/desk"), ("GET", "/api/desk?gallery"));
        let saved = |folder: &std::path::Path| {
            Desk::parse(&std::fs::read_to_string(folder.join("desk.json")).expect("file"))
                .expect("desk")
        };

        // Only the edit mode gets it: the page shown does not wait for it.
        let visitor = body(send(&app, gallery, "", "", &json!({})).await).await;
        assert_eq!(visitor["hidden"], json!([]));
        let shown = body(send(&app, get, "", &session, &json!({})).await).await;
        assert_eq!(shown["hidden"], json!([]));
        let mut desk = body(send(&app, gallery, "", &session, &json!({})).await).await;
        let ids: Vec<_> = desk["hidden"]
            .as_array()
            .expect("hidden")
            .iter()
            .map(|b| b["id"].clone())
            .collect();
        assert_eq!(ids, [json!("host-updates"), json!("host-tailscale")]);
        assert_eq!(
            desk["hidden"][0]["widget"],
            json!({"type": "host", "part": "updates"})
        );
        let tailscale = desk["hidden"][1].clone();

        // The page puts one on a page and sends the other back as hidden.
        let mut updates = desk["hidden"][0].clone();
        let blocks = &mut desk["pages"][0]["groups"][0]["blocks"];
        blocks.as_array_mut().expect("blocks").push(updates.clone());
        desk["hidden"] = json!([tailscale.clone()]);
        assert_eq!(
            send(&app, SAVE, PAGE, &session, &desk).await.status(),
            StatusCode::OK
        );
        let placed = saved(folder.path());
        let block = placed.blocks().find(|b| b.id == "host-updates");
        assert_eq!(
            json!(block.expect("placed").widget),
            json!({"type": "host", "part": "updates"})
        );
        assert!(
            placed.hidden.is_empty(),
            "the gallery stays out of desk.json"
        );

        // Removed again, it stays whole among the hidden blocks.
        updates["name"] = json!("Aggiornamenti");
        desk["revision"] = json!(placed.revision());
        desk["pages"][0]["groups"][0]["blocks"]
            .as_array_mut()
            .expect("blocks")
            .pop();
        desk["hidden"] = json!([updates, tailscale.clone()]);
        assert_eq!(
            send(&app, SAVE, PAGE, &session, &desk).await.status(),
            StatusCode::OK
        );
        let removed = saved(folder.path());
        assert_eq!(removed.hidden.len(), 1);
        assert_eq!(removed.hidden[0].name, "Aggiornamenti");
        assert!(removed.hidden[0].widget.is_some());

        // Right after a restart the page still has what it was offered.
        let restarted =
            |folder: &std::path::Path| app_with(folder.into(), Some(PASSWORD.into()), gallery_host);
        let folder = tempfile::tempdir().expect("folder");
        let app = restarted(folder.path());
        let session = enter(&app).await;
        let mut later = body(send(&app, get, "", "", &json!({})).await).await;
        let blocks = &mut later["pages"][0]["groups"][0]["blocks"];
        blocks
            .as_array_mut()
            .expect("blocks")
            .push(tailscale.clone());
        assert_eq!(
            send(&app, SAVE, PAGE, &session, &later).await.status(),
            StatusCode::OK
        );
        let block = saved(folder.path());
        let block = block.blocks().find(|b| b.id == "host-tailscale").cloned();
        assert_eq!(
            json!(block.expect("placed").widget),
            json!({"type": "host", "part": "tailscale"})
        );

        // One the server no longer finds is not saved as an empty block.
        std::fs::remove_file(&path).expect("removed");
        let folder = tempfile::tempdir().expect("folder");
        let app = restarted(folder.path());
        let session = enter(&app).await;
        let mut later = body(send(&app, get, "", "", &json!({})).await).await;
        later["hidden"] = json!([tailscale]);
        later["pages"][0]["name"] = json!("Nuova");
        assert_eq!(
            send(&app, SAVE, PAGE, &session, &later).await.status(),
            StatusCode::OK
        );
        assert!(saved(folder.path()).hidden.is_empty());
    }

    #[tokio::test]
    async fn a_service_gets_its_address_and_keys_from_the_page_and_never_gives_them_back() {
        let folder = tempfile::tempdir().expect("folder");
        let app = app_in(folder.path().into(), Some(PASSWORD.into()));
        let session = enter(&app).await;
        let connect = ("PUT", "/api/widget");
        let gallery = ("GET", "/api/desk?gallery");
        let desk = body(send(&app, gallery, "", &session, &json!({})).await).await;
        let services = desk["services"].as_array().expect("services");
        // Immich is on the desk already.
        assert!(services.iter().all(|s| s["kind"] != "immich"));
        let kuma = services
            .iter()
            .find(|s| s["kind"] == "uptime-kuma")
            .expect("kuma");
        assert_eq!(kuma["settings"], json!({"status_page": ""}));

        let new = json!({"revision": desk["revision"], "id": "photos-2", "kind": "pi-hole",
            "url": "http://pihole/", "secrets": {"password": " the-password "}});
        // Not from another page, nor without a session.
        let elsewhere = send(&app, connect, "https://evil.example", &session, &new).await;
        assert_eq!(elsewhere.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            send(&app, connect, PAGE, "", &new).await.status(),
            StatusCode::UNAUTHORIZED
        );
        let made = send(&app, connect, PAGE, &session, &new).await;
        assert_eq!(made.status(), StatusCode::OK);
        let made = body(made).await;
        assert_eq!(made["block"]["widget"], json!({"type": "pi-hole"}));
        assert_eq!(made["block"]["name"], "Pi-hole");
        let keys = std::fs::read_to_string(folder.path().join("keys.json")).expect("keys");
        assert!(
            keys.contains("\"photos-2-password\": \"the-password\""),
            "{keys}"
        );
        let file = std::fs::read_to_string(folder.path().join("desk.json")).expect("desk");
        assert!(file.contains("photos-2-password") && !file.contains("the-password"));

        // The same revision again is late.
        assert_eq!(
            send(&app, connect, PAGE, &session, &new).await.status(),
            StatusCode::CONFLICT
        );

        let asked = ("GET", "/api/widget?id=immich");
        let shown = body(send(&app, asked, "", &session, &json!({})).await).await;
        assert_eq!(
            shown,
            json!({"kind": "immich", "url": "http://secret-address/", "settings": {}, "secrets": ["key"]})
        );
        let visitor = send(&app, asked, "", "", &json!({})).await;
        assert_eq!(visitor.status(), StatusCode::UNAUTHORIZED);
        let net = ("GET", "/api/widget?id=net");
        assert_eq!(
            send(&app, net, "", &session, &json!({})).await.status(),
            StatusCode::NOT_FOUND
        );

        // A key left empty stays, but only for the same server.
        let elsewhere = json!({"revision": made["revision"], "id": "immich", "kind": "immich",
            "url": "http://immich:2283/", "secrets": {"key": ""}});
        let refused = send(&app, connect, PAGE, &session, &elsewhere).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let change = json!({"revision": made["revision"], "id": "immich", "kind": "immich",
            "url": "http://secret-address/immich/", "secrets": {"key": ""}});
        let changed = body(send(&app, connect, PAGE, &session, &change).await).await;
        assert!(!changed.to_string().contains("secret-address"));
        let file = std::fs::read_to_string(folder.path().join("desk.json")).expect("desk");
        assert!(file.contains("http://secret-address/immich/") && file.contains("SECRET_KEY"));

        // Another kind of widget, or one nobody reads, is refused.
        let wrong = json!({"revision": changed["revision"], "id": "immich", "kind": "nextcloud",
            "url": "http://immich:2283/"});
        let refused = send(&app, connect, PAGE, &session, &wrong).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let unknown =
            json!({"revision": changed["revision"], "id": "x", "kind": "json", "url": "http://a/"});
        let refused = send(&app, connect, PAGE, &session, &unknown).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn saves_keeps_the_previous_and_stops_the_second_of_two_changes() {
        let folder = tempfile::tempdir().expect("folder");
        let app = app_in(folder.path().into(), Some(PASSWORD.into()));
        let session = enter(&app).await;
        let get = ("GET", "/api/desk");
        let read = async || body(send(&app, get, "", &session, &json!({})).await).await;
        let mut desk = read().await;
        assert_eq!(desk["editing"], "open");
        let first = desk["revision"].clone();

        for name in ["Nuova", "Terza"] {
            desk["pages"][0]["name"] = json!(name);
            let saved = send(&app, SAVE, PAGE, &session, &desk).await;
            assert_eq!(saved.status(), StatusCode::OK);
            let revision = body(saved).await["revision"].clone();
            // The page saves its next change with it, without reading again.
            let repeated = send(&app, SAVE, PAGE, &session, &desk).await;
            assert_eq!(body(repeated).await["revision"], revision);
            let mut other = desk.clone();
            other["pages"][0]["name"] = json!("Altra");
            let late = send(&app, SAVE, PAGE, &session, &other).await;
            assert_eq!(late.status(), StatusCode::CONFLICT);
            desk = read().await;
            assert_eq!(desk["pages"][0]["name"], name);
            assert_eq!(desk["revision"], revision);
        }
        assert_ne!(desk["revision"], first);
        let file = std::fs::read_to_string(folder.path().join("desk.json")).expect("file");
        assert!(file.contains("SECRET_KEY"), "the widgets stay whole");

        let previous = std::fs::read_to_string(folder.path().join("desk.previous.json"));
        assert!(previous.expect("previous").contains("Nuova"));

        desk = read().await;
        desk["pages"][0]["id"] = json!("not valid");
        let wrong = send(&app, SAVE, PAGE, &session, &desk).await;
        assert_eq!(wrong.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body(wrong).await["detail"]
            .as_str()
            .expect("text")
            .contains("not valid"));

        desk = read().await;
        desk["pages"][0]["groups"][0]["blocks"][0]["icon"] = json!("http://a b/");
        let wrong = send(&app, SAVE, PAGE, &session, &desk).await;
        assert_eq!(wrong.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body(wrong).await["detail"]
            .as_str()
            .expect("text")
            .contains("domain"));
    }

    #[tokio::test]
    async fn nobody_writes_without_a_session_or_from_another_page() {
        let app = app();
        let session = enter(&app).await;
        let empty = json!({"revision": "", "pages": [], "link": "http://127.0.0.1:1/"});
        for target in [SAVE, ("POST", "/api/bookmark")] {
            for (origin, session, status) in [
                (PAGE, "guess", StatusCode::UNAUTHORIZED),
                ("https://desk.example:8450", &session, StatusCode::FORBIDDEN),
                ("null", &session, StatusCode::FORBIDDEN),
            ] {
                let answer = send(&app, target, origin, session, &empty).await;
                assert_eq!(answer.status(), status, "{target:?} {origin}");
            }
        }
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
        let session = enter(&app).await;
        let mut desk = body(ask("/api/desk", "localhost").await).await;
        desk["pages"] = json!([]);
        let answer = send(&app, SAVE, PAGE, &session, &desk).await;
        assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert!(body(answer).await["detail"]
            .as_str()
            .expect("text")
            .contains("permission"));
    }

    #[tokio::test]
    async fn proposes_only_for_addresses_of_the_web() {
        let app = app();
        let session = enter(&app).await;
        let target = ("POST", "/api/bookmark");
        let file = json!({"link": "file:///etc/passwd"});
        let answer = send(&app, target, PAGE, &session, &file).await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let silent = json!({"link": "http://127.0.0.1:1/"});
        let answer = send(&app, target, PAGE, &session, &silent).await;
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
