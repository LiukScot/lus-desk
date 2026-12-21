use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};

const KEY: &str = "the-key";

fn services() -> Services {
    Services::new(Client::new(), |name| (name == "KEY").then(|| KEY.into()))
}

/// A service on this computer that answers with `routes`.
async fn serve(routes: Router) -> Url {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("port");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, routes).await });
    Url::parse(&format!("http://{address}/")).expect("url")
}

/// Answers only to a request that carries the key in `header`.
fn guarded(
    header: &'static str,
    expected: &'static str,
    answer: Value,
) -> axum::routing::MethodRouter {
    get(move |headers: HeaderMap| async move {
        if headers.get(header).is_some_and(|value| value == expected) {
            Ok(Json(answer))
        } else {
            Err(StatusCode::UNAUTHORIZED)
        }
    })
}

fn key() -> KeyName {
    KeyName("KEY".into())
}

async fn read(widget: Value, url: &Url) -> Figures {
    let mut widget = widget;
    widget["url"] = json!(url);
    let widget: Widget = serde_json::from_value(widget).expect("widget");
    services().read(&widget).await.expect("a service")
}

/// An extra figure, shown only when chosen, has a `+` before its label.
fn shown(figures: Figures) -> Vec<(String, Value)> {
    let figures = figures.expect("figures").into_iter();
    let label = |f: &Figure| format!("{}{}", if f.extra { "+" } else { "" }, f.label);
    figures.map(|f| (label(&f), f.value)).collect()
}

fn expected(figures: Value) -> Vec<(String, Value)> {
    let pairs = figures.as_array().expect("pairs").iter();
    pairs
        .map(|pair| (pair[0].as_str().expect("label").into(), pair[1].clone()))
        .collect()
}

#[tokio::test]
async fn reads_the_services_with_a_key() {
    let counts = json!({"data": {
        "runningContainers": 25, "stoppedContainers": 2,
        "totalContainers": 27, "unhealthyContainers": 0,
    }});
    let updates = json!({"data": {"imagesWithUpdates": 1, "totalImages": 35}});
    let speed = json!({"data": {"download_bits": 32311704, "upload_bits": 16760152, "ping": 71.8}});
    let photos = json!({
        "photos": 5490, "videos": 679, "usage": 14027097181_u64,
        "usagePhotos": 5406376818_u64, "usageVideos": 8620720363_u64,
    });
    // An older Nextcloud without the shares.
    let cloud = json!({"ocs": {"data": {
        "nextcloud": {
            "system": {"freespace": 154053812224_u64},
            "storage": {"num_files": 172954, "num_users": 2},
        },
        "activeUsers": {"last24hours": 2},
    }}});
    let url = serve(
        Router::new()
            .route(
                "/api/agents/0/containers/counts",
                guarded("x-api-key", KEY, counts),
            )
            .route(
                "/api/agents/0/images/updates/summary",
                guarded("x-api-key", KEY, updates),
            )
            .route(
                "/api/v1/results/latest",
                guarded("authorization", "Bearer the-key", speed),
            )
            .route("/api/server/statistics", guarded("x-api-key", KEY, photos))
            .route(
                "/ocs/v2.php/apps/serverinfo/api/v1/info",
                guarded("nc-token", KEY, cloud),
            ),
    )
    .await;
    for (widget, figures) in [
        (
            json!({"type": "arcane", "key": "KEY", "environment": "0"}),
            json!([
                ["running", 25.0],
                ["stopped", 2.0],
                ["updates", 1.0],
                ["+total", 27.0],
                ["+unhealthy", 0.0],
                ["+images", 35.0]
            ]),
        ),
        (
            json!({"type": "speedtest", "key": "KEY"}),
            json!([
                ["download", 32311704.0],
                ["upload", 16760152.0],
                ["ping", 71.8]
            ]),
        ),
        (
            json!({"type": "immich", "key": "KEY"}),
            json!([
                ["photos", 5490.0],
                ["videos", 679.0],
                ["storage", 14027097181.0],
                ["+photo-storage", 5406376818.0],
                ["+video-storage", 8620720363.0]
            ]),
        ),
        (
            json!({"type": "nextcloud", "key": "KEY"}),
            json!([
                ["free-space", 154053812224.0],
                ["active-users", 2.0],
                ["files", 172954.0],
                ["+users", 2.0]
            ]),
        ),
    ] {
        assert_eq!(shown(read(widget, &url).await), expected(figures));
    }
}

#[tokio::test]
async fn counts_the_last_beat_of_each_site() {
    let beats = json!({
        "heartbeatList": {
            "1": [{"status": 0}, {"status": 1}],
            "2": [{"status": 1}, {"status": 0}],
            "3": [{"status": 3}],
            "4": [],
        },
        "uptimeList": {"1_24": 1, "2_24": 0.5},
    });
    let url = serve(Router::new().route(
        "/api/status-page/heartbeat/casa",
        get(|| async { Json(beats) }),
    ))
    .await;
    let figures = read(json!({"type": "uptime-kuma", "status_page": "casa"}), &url).await;
    assert_eq!(
        shown(figures),
        expected(json!([
            ["up", 1],
            ["down", 1],
            ["uptime", 75.0],
            ["+pending", 0.0],
            ["+maintenance", 1.0]
        ]))
    );
}

/// The shape in Cloudflare's API reference: the key is not set on the server yet.
#[tokio::test]
async fn counts_the_zones_and_the_tunnels_that_serve() {
    let zones = json!({"success": true, "result": [
        {"name": "example.com", "status": "active"},
        {"name": "example.org", "status": "pending"},
    ]});
    let tunnels = json!({"success": true, "result": [
        {"name": "home", "status": "healthy"},
        {"name": "old", "status": "down"},
        {"name": "new", "status": "inactive"},
    ]});
    let url = serve(
        Router::new()
            .route("/zones", guarded("authorization", "Bearer the-key", zones))
            .route(
                "/accounts/acc1/cfd_tunnel",
                guarded("authorization", "Bearer the-key", tunnels),
            ),
    )
    .await;
    let widget = json!({"type": "cloudflare", "key": "KEY", "account": "acc1"});
    let figures = read(widget, &url).await.expect("figures");
    assert_eq!(
        shown(Ok(figures.clone())),
        expected(json!([["zones", 1], ["tunnels", 1], ["tunnels-down", 1]]))
    );
    assert!(figures[2].alert && !figures[1].alert);
}

/// The answer in NextDNS's documentation: the key is not set on the server yet.
#[tokio::test]
async fn counts_the_queries_next_dns_blocked() {
    let status = json!({
        "data": [
            {"status": "default", "queries": 1842},
            {"status": "blocked", "queries": 246},
            {"status": "allowed", "queries": 37}
        ],
        "meta": {"pagination": {"cursor": null}}
    });
    let url = serve(Router::new().route(
        "/profiles/abc123/analytics/status",
        get(guarded("x-api-key", KEY, status)),
    ))
    .await;
    let widget = json!({"type": "next-dns", "key": "KEY", "profile": "abc123"});
    let figures = shown(read(widget, &url).await);
    assert_eq!(
        figures[..2],
        expected(json!([["queries", 2125.0], ["blocked", 246.0]]))
    );
    assert_eq!(figures[2].0, "+blocked-share");
    let share = figures[2].1.as_f64().expect("share");
    assert!((share - 11.576).abs() < 0.01);
}

/// The content the host reader wrote, for the Nextcloud block.
fn host_file(name: &str) -> Option<String> {
    let path = std::env::temp_dir().join("lus-desk-services-host.json");
    match name {
        "KEY" => Some(KEY.into()),
        "LUS_DESK_HOST" => Some(path.to_string_lossy().into()),
        _ => None,
    }
}

#[tokio::test]
async fn adds_the_backup_to_nextcloud_when_the_host_reader_wrote_it() {
    let cloud = json!({"ocs": {"data": {
        "nextcloud": {"system": {"freespace": 1}, "storage": {"num_files": 2}},
        "activeUsers": {"last24hours": 3},
    }}});
    let url = serve(Router::new().route(
        "/ocs/v2.php/apps/serverinfo/api/v1/info",
        guarded("nc-token", KEY, cloud),
    ))
    .await;
    let widget: Widget =
        serde_json::from_value(json!({"type": "nextcloud", "url": url, "key": "KEY"}))
            .expect("widget");
    let services = Services::new(Client::new(), host_file);
    let path = host_file("LUS_DESK_HOST").expect("path");
    let hour_ago = now() - 3600;
    let facts =
        json!({"written": now(), "nextcloud": {"last_archive": hour_ago, "running": false}});
    std::fs::write(&path, facts.to_string()).expect("host file");
    let figures = services
        .read(&widget)
        .await
        .expect("a service")
        .expect("figures");
    std::fs::remove_file(&path).expect("removed");
    let labels: Vec<_> = figures.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "free-space",
            "active-users",
            "files",
            "backup",
            "backup-age"
        ]
    );
    assert_eq!(figures[3].value, "ok");
    // Without the file the block shows what Nextcloud says, without a problem.
    let figures = services
        .read(&widget)
        .await
        .expect("a service")
        .expect("figures");
    assert_eq!(figures.len(), 3);
}

/// The Vodafone Station's answer on the server, one site of the page.
#[tokio::test]
async fn reads_one_site_of_the_page() {
    let beats = json!({
        "heartbeatList": {
            "3": [
                {"status": 0, "time": "2026-12-20 23:20:01", "msg": "", "ping": null},
                {"status": 1, "time": "2026-12-20 23:21:01", "msg": "", "ping": 1}
            ],
            "4": [{"status": 0, "ping": null}],
        },
        "uptimeList": {"3_24": 1, "4_24": 0.5},
    });
    let url = serve(Router::new().route(
        "/api/status-page/heartbeat/casa",
        get(|| async { Json(beats) }),
    ))
    .await;
    let site =
        |monitor: u64| json!({"type": "uptime-kuma", "status_page": "casa", "monitor": monitor});
    let up = read(site(3), &url).await.expect("figures");
    assert_eq!(
        shown(Ok(up.clone())),
        expected(json!([["status", "up"], ["ping", 1.0], ["uptime", 100.0]]))
    );
    assert!(!up[0].alert);
    let down = read(site(4), &url).await.expect("figures");
    assert_eq!(
        shown(Ok(down.clone())),
        expected(json!([["status", "down"], ["uptime", 50.0]]))
    );
    assert!(down[0].alert);
    assert!(matches!(
        read(site(9), &url).await,
        Err(Problem::Unexpected(_))
    ));
}

#[tokio::test]
async fn a_disk_fails_only_for_the_checks_that_count() {
    let disk = |status: u64| json!({"device": {"device_status": status}, "smart": {}});
    let summary = json!({"data": {"summary": {
        "ok": disk(0), "smart": disk(1), "scrutiny": disk(2),
        "new": {"device": {"device_status": 0}},
        "old": {"device": {"device_status": 3, "archived": true}, "smart": {}},
    }}});
    let settings = json!({"settings": {"metrics": {"status_threshold": 1}}});
    let url = serve(
        Router::new()
            .route("/api/summary", get(|| async { Json(summary) }))
            .route("/api/settings", get(|| async { Json(settings) })),
    )
    .await;
    assert_eq!(
        shown(read(json!({"type": "scrutiny"}), &url).await),
        expected(json!([["passed", 2], ["failed", 1], ["unknown", 1]]))
    );
}

#[tokio::test]
async fn home_assistant_counts_come_as_text() {
    let url = serve(Router::new().route(
        "/api/template",
        post(|| async { r#"{"person": [1, 1], "light": [0, 5], "switch": [0, 1]}"# }),
    ))
    .await;
    assert_eq!(
        shown(read(json!({"type": "home-assistant", "key": "KEY"}), &url).await),
        expected(json!([
            ["people-home", "1 / 1"],
            ["lights-on", "0 / 5"],
            ["switches-on", "0 / 1"]
        ]))
    );
}

#[tokio::test]
async fn pi_hole_logs_in_once_and_again_when_the_session_ends() {
    let logins = Arc::new(AtomicUsize::new(0));
    let (count, current) = (logins.clone(), logins.clone());
    let url = serve(
        Router::new()
            .route(
                "/api/auth",
                post(move |Json(body): Json<Value>| async move {
                    assert_eq!(body["password"], KEY);
                    let number = count.fetch_add(1, Ordering::SeqCst) + 1;
                    Json(json!({"session": {"sid": format!("sid-{number}")}}))
                }),
            )
            .route(
                "/api/stats/summary",
                get(move |headers: HeaderMap| async move {
                    let sid = format!("sid-{}", current.load(Ordering::SeqCst));
                    if headers["x-ftl-sid"] != sid.as_str() {
                        return Err(StatusCode::UNAUTHORIZED);
                    }
                    Ok(Json(json!({
                        "queries": {
                            "total": 9, "percent_blocked": 12.5, "blocked": 1,
                            "unique_domains": 4, "forwarded": 3, "cached": 5,
                        },
                        "clients": {"active": 2},
                        "gravity": {"domains_being_blocked": 100},
                    })))
                }),
            ),
    )
    .await;
    let services = services();
    let widget = Widget::PiHole {
        url,
        password: key(),
    };
    let figures = json!([
        ["queries", 9.0],
        ["blocked", 12.5],
        ["blocklist", 100.0],
        ["+blocked-queries", 1.0],
        ["+unique-domains", 4.0],
        ["+forwarded", 3.0],
        ["+cached", 5.0],
        ["+clients", 2.0]
    ]);
    for _ in 0..2 {
        let read = services.read(&widget).await.expect("a service");
        assert_eq!(shown(read), expected(figures.clone()));
    }
    assert_eq!(logins.load(Ordering::SeqCst), 1);
    logins.store(5, Ordering::SeqCst);
    let read = services.read(&widget).await.expect("a service");
    assert_eq!(shown(read), expected(figures));
    assert_eq!(logins.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn beszel_finds_the_system_by_its_name() {
    let systems = json!({"items": [
        {"name": "altro", "status": "down", "info": {}},
        {"name": "casa", "status": "up", "info": {
            "cpu": 2.05, "mp": 36.3, "dp": 79.4,
            "la": [0.23, 0.3, 0.31], "dt": 71.85, "bb": 34163, "u": 773678,
        }},
    ]});
    let routes = Router::new()
        .route(
            "/api/collections/_superusers/auth-with-password",
            post(|| async { Json(json!({"token": "t"})) }),
        )
        .route(
            "/api/collections/systems/records",
            guarded("authorization", "Bearer t", systems),
        );
    let url = serve(routes).await;
    let widget = |system: &str| json!({"type": "beszel", "user": "KEY", "password": "KEY", "system": system});
    assert_eq!(
        shown(read(widget("casa"), &url).await),
        expected(json!([
            ["status", "up"],
            ["cpu", 2.05],
            ["memory", 36.3],
            ["disk", 79.4],
            ["+load", 0.23],
            ["+temperature", 71.85],
            ["+network", 34163.0],
            ["+uptime", 773678.0]
        ]))
    );
    let missing = read(widget("nas"), &url).await;
    assert!(matches!(missing, Err(Problem::Unexpected(text)) if text.contains("nas")));
}

#[tokio::test]
async fn the_json_widget_shows_the_fields_it_is_given() {
    let url = serve(Router::new().route("/", get(|| async { Json(json!({"a": {"b": 3}})) }))).await;
    let widget = |pointer: &str| json!({"type": "json", "fields": [{"label": "Attivi", "pointer": pointer}]});
    assert_eq!(
        shown(read(widget("/a/b"), &url).await),
        expected(json!([["Attivi", 3]]))
    );
    assert_eq!(
        read(widget("/a/c"), &url).await,
        Err(Problem::Unexpected("no /a/c".into()))
    );
}

#[tokio::test]
async fn each_problem_has_its_own_name() {
    let url = serve(
        Router::new()
            .route(
                "/api/server/statistics",
                guarded("x-api-key", "another", json!({})),
            )
            .route("/text/api/server/statistics", get(|| async { "<html>" })),
    )
    .await;
    let immich = |key: &str| json!({"type": "immich", "key": key});
    assert_eq!(read(immich("KEY"), &url).await, Err(Problem::Refused));
    assert_eq!(
        read(immich("NONE"), &url).await,
        Err(Problem::MissingKey("NONE".into()))
    );
    let nowhere = url.join("/nowhere").expect("url");
    assert_eq!(
        read(immich("KEY"), &nowhere).await,
        Err(Problem::Unexpected("404 Not Found".into()))
    );
    let text = url.join("/text").expect("url");
    assert!(matches!(
        read(immich("KEY"), &text).await,
        Err(Problem::Unexpected(_))
    ));
    let closed = Url::parse("http://127.0.0.1:1/").expect("url");
    assert_eq!(
        read(immich("KEY"), &closed).await,
        Err(Problem::Unreachable)
    );
}
