//! What changes on the page: figures, states of the containers and system
//! samples. Services are read only while somebody has the page open.

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use futures_util::future::join_all;
use serde::Serialize;
use tokio::sync::{broadcast, watch, Notify};
use tokio::time::sleep;

use crate::desk::{Block, Desk, Widget};
use crate::docker::{self, ContainerState};
use crate::gallery;
use crate::history::{self, Glances, History, Sample};
use crate::services::{Figure, Problem, Services};

const SERVICES_INTERVAL: Duration = Duration::from_secs(30);
const CONTAINERS_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Reading {
    Figures { figures: Vec<Figure> },
    Problem(Problem),
}

/// By the id of the block.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct State {
    /// Tells an open page that the desk was changed somewhere else.
    revision: String,
    readings: BTreeMap<String, Reading>,
    containers: BTreeMap<String, ContainerState>,
}

pub struct Live {
    desk: Mutex<Arc<Desk>>,
    services: Services,
    http: reqwest::Client,
    docker: Option<String>,
    state: watch::Sender<State>,
    samples: broadcast::Sender<Sample>,
    history: Mutex<History>,
    hostname: OnceLock<String>,
    opened: [Notify; 2],
    /// A block put back on a page is read at once, not at the next round.
    changed: [Notify; 2],
    /// Every widget the gallery found since the start, so one that Glances or
    /// Kuma stop giving for a while can still be placed by an open page.
    found: Mutex<Vec<Block>>,
}

impl Live {
    pub fn new(
        desk: Desk,
        services: Services,
        http: reqwest::Client,
        docker: Option<String>,
    ) -> Arc<Self> {
        let state = State {
            revision: desk.revision(),
            ..State::default()
        };
        Arc::new(Live {
            desk: Mutex::new(Arc::new(desk)),
            services,
            http,
            docker,
            state: watch::Sender::new(state),
            samples: broadcast::Sender::new(4),
            history: Mutex::default(),
            hostname: OnceLock::new(),
            opened: Default::default(),
            changed: Default::default(),
            found: Mutex::default(),
        })
    }

    pub fn desk(&self) -> Arc<Desk> {
        self.desk.lock().expect("desk").clone()
    }

    pub fn replace(&self, desk: Desk) {
        // Before the pages hear of it: they ask for it at once.
        let desk = Arc::new(desk);
        *self.desk.lock().expect("desk") = desk.clone();
        let mut new = false;
        self.state.send_modify(|state| {
            let ids: HashSet<&str> = desk.blocks().map(|block| block.id.as_str()).collect();
            state.readings.retain(|id, _| ids.contains(id.as_str()));
            state.containers.retain(|id, _| ids.contains(id.as_str()));
            state.revision = desk.revision();
            new = desk
                .blocks()
                .any(|block| block.widget.is_some() && !state.readings.contains_key(&block.id));
        });
        // A move or a rename does not read every service again.
        if new {
            self.changed.iter().for_each(Notify::notify_one);
        }
    }

    /// The widgets the server found that the desk has not: the host reader's
    /// parts, Glances' sensors and interfaces, the sites of each Kuma page.
    /// Asks Kuma, so only the edit mode calls it.
    pub async fn gallery(&self) -> Vec<Block> {
        let desk = self.desk();
        let mut found = self
            .services
            .host()
            .map(|facts| gallery::host(&facts.parts()))
            .unwrap_or_default();
        found.extend(gallery::glances(
            self.history.lock().expect("history").names(),
        ));
        let pages: Vec<_> = desk
            .blocks()
            .filter_map(|block| match &block.widget {
                Some(Widget::UptimeKuma {
                    url,
                    status_page,
                    monitor: None,
                }) => Some((url.clone(), status_page.clone())),
                _ => None,
            })
            .collect();
        for (url, page) in pages {
            match self.services.kuma_sites(&url, &page).await {
                Ok(sites) => found.extend(gallery::kuma(&desk, &url, &page, &sites)),
                Err(problem) => tracing::debug!(
                    ?problem,
                    "[developer] The sites of a Kuma page could not be read"
                ),
            }
        }
        let mut all = self.found.lock().expect("found");
        for block in found {
            match all.iter_mut().find(|known| known.id == block.id) {
                Some(known) => *known = block,
                None => all.push(block),
            }
        }
        gallery::offered(&desk, all.clone())
    }

    /// What the gallery found and `desk` has not, without asking anything.
    pub fn offered(&self, desk: &Desk) -> Vec<Block> {
        gallery::offered(desk, self.found.lock().expect("found").clone())
    }

    pub fn watch(&self) -> (watch::Receiver<State>, broadcast::Receiver<Sample>) {
        let receivers = (self.state.subscribe(), self.samples.subscribe());
        self.opened.iter().for_each(Notify::notify_one);
        receivers
    }

    pub fn history(&self) -> serde_json::Result<String> {
        serde_json::to_string(&*self.history.lock().expect("history"))
    }

    /// `None` until Glances has answered.
    pub fn hostname(&self) -> Option<&str> {
        self.hostname.get().map(String::as_str)
    }

    pub fn start(self: &Arc<Self>, glances: Option<Glances>) {
        let live = self.clone();
        tokio::spawn(async move {
            live.while_open(0, SERVICES_INTERVAL, || live.read_services())
                .await;
        });
        if self.docker.is_some() {
            let live = self.clone();
            tokio::spawn(async move {
                live.while_open(1, CONTAINERS_INTERVAL, || live.read_containers())
                    .await;
            });
        }
        if let Some(glances) = glances {
            tokio::spawn(self.clone().sample(glances));
        }
    }

    async fn while_open<F: Future<Output = ()>>(
        &self,
        opened: usize,
        interval: Duration,
        read: impl Fn() -> F,
    ) {
        loop {
            while self.state.receiver_count() == 0 {
                self.opened[opened].notified().await;
            }
            read().await;
            tokio::select! {
                () = sleep(interval) => {}
                () = self.changed[opened].notified() => {}
            }
        }
    }

    /// Each reading goes to the page as it arrives: a slow service does not
    /// hold back the others.
    async fn read_services(&self) {
        let desk = self.desk();
        join_all(desk.blocks().map(|block| async move {
            let widget = block.widget.as_ref()?;
            let reading = match self.services.read(widget).await? {
                Ok(figures) => Reading::Figures { figures },
                Err(problem) => Reading::Problem(problem),
            };
            self.state.send_if_modified(|state| {
                let old = state.readings.insert(block.id.clone(), reading.clone());
                old.as_ref() != Some(&reading)
            });
            Some(())
        }))
        .await;
    }

    async fn read_containers(&self) {
        let Some(address) = &self.docker else { return };
        let states = docker::read(&self.http, address).await;
        if let Err(error) = &states {
            tracing::warn!(%error, "[developer] Docker did not answer: check LUS_DESK_DOCKER");
        }
        let containers = self
            .desk()
            .blocks()
            .filter_map(|block| {
                let name = block.container.as_ref()?;
                let state = match &states {
                    Ok(states) => states.get(name).copied(),
                    Err(_) => Some(ContainerState::Unknown),
                };
                Some((block.id.clone(), state.unwrap_or(ContainerState::Missing)))
            })
            .collect();
        self.state.send_if_modified(|state| {
            let changed = state.containers != containers;
            state.containers = containers;
            changed
        });
    }

    async fn sample(self: Arc<Self>, mut glances: Glances) {
        let mut timer = tokio::time::interval(history::INTERVAL);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut working = true;
        let mut warned = false;
        loop {
            timer.tick().await;
            if self.hostname.get().is_none() {
                match glances.hostname().await {
                    Ok(name) => {
                        self.hostname.get_or_init(|| name);
                    }
                    Err(error) if !warned => {
                        tracing::warn!(%error, "[developer] Glances did not give the name of the server");
                        warned = true;
                    }
                    Err(_) => {}
                }
            }
            match glances.read().await {
                Ok(sample) => {
                    working = true;
                    self.history.lock().expect("history").add(&sample);
                    // It fails when nobody has the page open.
                    let _ = self.samples.send(sample);
                }
                Err(error) => {
                    if working {
                        tracing::warn!(%error, "[developer] Glances did not answer: check LUS_DESK_GLANCES");
                    }
                    working = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::{response::IntoResponse, routing::get, Json, Router};
    use serde_json::{json, Value};
    use tokio::time::timeout;

    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);

    /// A service, Docker and Glances on this computer, counting the visits to
    /// the service.
    async fn serve(visits: Arc<AtomicUsize>) -> String {
        let service = move || async move {
            visits.fetch_add(1, Ordering::SeqCst);
            Json(json!({"active": 3}))
        };
        let containers = json!([{"Names": ["/app"], "State": "running", "Status": "Up 2 hours"}]);
        let sensors = json!({"data": [{"label": "Tctl", "unit": "C", "value": 50}]});
        let routes = Router::new()
            .route("/service", get(service))
            .route("/containers/json", get(async move || Json(containers)))
            .route("/api/5/sensors", get(async move || Json(sensors)))
            .route(
                "/api/5/system",
                get(async || Json(json!({"hostname": "home", "os_name": "Linux"}))),
            )
            .route("/api/5/network", get(async || Json(json!({"data": []}))));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let address = listener.local_addr().expect("address");
        tokio::spawn(async move { axum::serve(listener, routes).await });
        format!("http://{address}")
    }

    fn live(address: &str, docker: &str) -> Arc<Live> {
        let area = json!({"x": 0, "y": 0, "w": 1, "h": 1});
        let block = |id: &str, more: Value| {
            let mut block = json!({"id": id, "name": id, "desktop": area, "phone": area});
            let more = more.as_object().expect("object").clone();
            block.as_object_mut().expect("object").extend(more);
            block
        };
        let widget = json!({"type": "json", "url": format!("{address}/service"), "fields": [{"label": "Active", "pointer": "/active"}]});
        let blocks = [
            block("app", json!({"container": "app", "widget": widget})),
            block("gone", json!({"container": "gone"})),
        ];
        let desk = json!({"version": 1, "pages": [{"id": "p", "name": "P", "groups": [
            {"id": "g", "name": "G", "desktop": area, "phone": area, "blocks": blocks}
        ]}]});
        let http = reqwest::Client::new();
        Live::new(
            serde_json::from_value(desk).expect("desk"),
            Services::new(http.clone(), |_| None),
            http,
            Some(docker.into()),
        )
    }

    #[tokio::test]
    async fn offers_each_site_of_a_kuma_page_and_remembers_it_when_kuma_stops() {
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = asked.clone();
        // The shape of Uptime Kuma 2's answer, with other names.
        let page = json!({"config": {"slug": "casa", "title": "Casa"}, "incidents": [],
            "publicGroupList": [
                {"id": 1, "name": "Rete", "weight": 1, "monitorList": [
                    {"id": 3, "name": "Modem", "sendUrl": 0, "type": "http"}]},
                {"id": 2, "name": "Vuoto", "weight": 2, "monitorList": []}],
            "maintenanceList": []});
        let answer = move || async move {
            match counted.fetch_add(1, Ordering::SeqCst) {
                0 => Json(page.clone()).into_response(),
                _ => axum::http::StatusCode::BAD_GATEWAY.into_response(),
            }
        };
        let routes = Router::new().route("/api/status-page/casa", get(answer));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let address = listener.local_addr().expect("address");
        tokio::spawn(async move { axum::serve(listener, routes).await });
        let area = json!({"x": 0, "y": 0, "w": 4, "h": 2});
        let kuma = |id: &str, url: String| {
            json!({"id": id, "name": id, "desktop": area, "phone": area,
            "widget": {"type": "uptime-kuma", "url": url, "status_page": "casa"}})
        };
        let blocks = [
            kuma("kuma", format!("http://{address}/")),
            // A Kuma that does not answer leaves out only its own sites.
            kuma("other", "http://127.0.0.1:1/".into()),
        ];
        let desk = json!({"version": 2, "pages": [{"id": "p", "name": "P", "groups": [
            {"id": "g", "name": "G", "desktop": area, "phone": area, "blocks": blocks}
        ]}]});
        let desk = Desk::parse(&desk.to_string()).expect("desk");
        let http = reqwest::Client::new();
        let live = Live::new(
            desk.clone(),
            Services::new(http.clone(), |_| None),
            http,
            None,
        );

        let ids = |blocks: Vec<Block>| {
            blocks
                .into_iter()
                .map(|b| (b.id, b.name))
                .collect::<Vec<_>>()
        };
        let modem = vec![("kuma-casa-3".to_string(), "Modem".to_string())];
        assert_eq!(ids(live.gallery().await), modem);
        assert_eq!(ids(live.gallery().await), modem, "Kuma stopped answering");
        assert_eq!(ids(live.offered(&desk)), modem);
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn an_open_page_receives_figures_containers_and_samples() {
        let address = serve(Arc::default()).await;
        let live = live(&address, &address);
        assert_eq!(live.hostname(), None);
        let (mut state, mut samples) = live.watch();
        live.start(Some(Glances::new(reqwest::Client::new(), &address)));

        let full = |state: &State| state.readings.len() == 1 && state.containers.len() == 2;
        let state = timeout(LIMIT, state.wait_for(full))
            .await
            .expect("in time")
            .expect("state")
            .clone();
        let state = serde_json::to_value(state).expect("json");
        assert_eq!(state["readings"]["app"]["figures"][0]["value"], 3);
        assert_eq!(
            state["containers"],
            json!({"app": "running", "gone": "missing"})
        );

        let sample = timeout(LIMIT, samples.recv()).await.expect("in time");
        assert_eq!(sample.expect("sample").values["temperature:Tctl"], 50.0);
        assert!(live.history().expect("history").contains("50"));
        assert_eq!(live.hostname(), Some("home"));
    }

    #[tokio::test]
    async fn docker_that_does_not_answer_is_not_a_stopped_container() {
        let live = live("http://127.0.0.1:1", "http://127.0.0.1:1");
        live.read_containers().await;
        let state = serde_json::to_value(&*live.state.borrow()).expect("json");
        assert_eq!(
            state["containers"],
            json!({"app": "unknown", "gone": "unknown"})
        );
    }

    #[tokio::test]
    async fn a_changed_desk_reaches_the_open_pages_without_what_was_removed() {
        let live = live("http://127.0.0.1:1", "http://127.0.0.1:1");
        let (mut state, _samples) = live.watch();
        live.read_containers().await;
        let before = state.borrow_and_update().revision.clone();
        live.replace(Desk::empty());
        timeout(LIMIT, state.changed())
            .await
            .expect("in time")
            .expect("state");
        let after = state.borrow();
        assert_ne!(after.revision, before);
        assert_eq!(after.revision, live.desk().revision());
        assert!(after.containers.is_empty());
    }

    #[tokio::test]
    async fn services_are_read_only_while_a_page_is_open() {
        const SHORT: Duration = Duration::from_millis(5);
        let visits = Arc::new(AtomicUsize::new(0));
        let address = serve(visits.clone()).await;
        let live = live(&address, &address);
        let reader = live.clone();
        tokio::spawn(async move {
            reader.while_open(0, SHORT, || reader.read_services()).await;
        });

        // These two waits watch for visits that must not happen.
        sleep(SHORT * 20).await;
        assert_eq!(visits.load(Ordering::SeqCst), 0);

        let page = live.watch();
        timeout(LIMIT, async {
            while visits.load(Ordering::SeqCst) < 3 {
                sleep(SHORT).await;
            }
        })
        .await
        .expect("visits while the page is open");

        drop(page);
        sleep(SHORT * 20).await;
        let closed = visits.load(Ordering::SeqCst);
        sleep(SHORT * 20).await;
        assert_eq!(visits.load(Ordering::SeqCst), closed);
    }

    #[tokio::test]
    async fn a_changed_desk_is_read_at_once() {
        let visits = Arc::new(AtomicUsize::new(0));
        let address = serve(visits.clone()).await;
        let live = live(&address, &address);
        let _page = live.watch();
        let reader = live.clone();
        tokio::spawn(async move {
            reader
                .while_open(0, LIMIT * 10, || reader.read_services())
                .await;
        });
        let visited = |count| {
            let visits = visits.clone();
            async move {
                while visits.load(Ordering::SeqCst) < count {
                    sleep(Duration::from_millis(5)).await;
                }
            }
        };
        timeout(LIMIT, visited(1)).await.expect("first reading");
        live.replace(live.desk().as_ref().clone());
        // This wait watches for a reading that must not happen.
        sleep(Duration::from_millis(100)).await;
        assert_eq!(visits.load(Ordering::SeqCst), 1, "nothing new to read");
        let mut desk = live.desk().as_ref().clone();
        let block = desk.pages[0].groups[0].blocks.remove(0);
        live.replace(desk.clone());
        desk.pages[0].groups[0].blocks.push(block);
        live.replace(desk);
        timeout(LIMIT, visited(2))
            .await
            .expect("read again before the next round");
    }
}
