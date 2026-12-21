//! Reads the numbers each widget shows from its service.

use std::collections::HashMap;
use std::sync::Mutex;

use reqwest::{Client, RequestBuilder, StatusCode};
use serde::Serialize;
use serde_json::{json, Value};
use url::Url;

use crate::desk::{Format, KeyName, Widget};
use crate::host;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A number and its name. The page translates the names it knows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figure {
    pub label: String,
    pub value: Value,
    pub format: Format,
    /// Shown only when chosen in the edit mode.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub extra: bool,
    /// Something to look at: a failed backup, a key about to expire.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub alert: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "problem", content = "detail", rename_all = "kebab-case")]
pub enum Problem {
    /// The name of the key that is not set.
    MissingKey(String),
    /// The service does not accept the key.
    Refused,
    Unreachable,
    /// The service answered something else than expected.
    Unexpected(String),
    /// The host reader is not installed.
    NoHost,
    /// The host reader last wrote this many minutes ago.
    HostLate(u64),
}

type Figures = Result<Vec<Figure>, Problem>;

pub struct Services {
    http: Client,
    key: fn(&str) -> Option<String>,
    /// Beszel and Pi-hole give a token at login, and Pi-hole only a few at a
    /// time, so it is used until it expires.
    tokens: Mutex<HashMap<String, String>>,
}

fn figure(label: &str, value: impl Into<Value>, format: Format) -> Figure {
    Figure {
        label: label.into(),
        value: value.into(),
        format,
        extra: false,
        alert: false,
    }
}

/// The figures a service may leave out, in older versions or without the
/// sensor: each one that is there, as an extra.
fn extras(answer: &Value, wanted: &[(&str, &str, Format)]) -> Vec<Figure> {
    wanted
        .iter()
        .filter_map(|(label, pointer, format)| {
            let value = answer.pointer(pointer)?.as_f64()?;
            Some(Figure {
                extra: true,
                ..figure(label, value, *format)
            })
        })
        .collect()
}

fn address(base: &Url, path: &str) -> String {
    format!("{}{path}", base.as_str().trim_end_matches('/'))
}

fn at<'a>(answer: &'a Value, pointer: &str) -> Result<&'a Value, Problem> {
    answer
        .pointer(pointer)
        .ok_or_else(|| Problem::Unexpected(format!("no {pointer}")))
}

fn number(answer: &Value, pointer: &str) -> Result<f64, Problem> {
    at(answer, pointer)?
        .as_f64()
        .ok_or_else(|| Problem::Unexpected(format!("{pointer} is not a number")))
}

async fn fetch(request: RequestBuilder) -> Result<Value, Problem> {
    let answer = request.send().await.map_err(|error| {
        tracing::debug!(%error, "[developer] A service did not answer");
        Problem::Unreachable
    })?;
    match answer.status() {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(Problem::Refused),
        status if !status.is_success() => Err(Problem::Unexpected(status.to_string())),
        _ => answer
            .json()
            .await
            .map_err(|_| Problem::Unexpected("the answer is not JSON".into())),
    }
}

impl Services {
    pub fn new(http: Client, key: fn(&str) -> Option<String>) -> Self {
        Services {
            http,
            key,
            tokens: Mutex::default(),
        }
    }

    fn key(&self, name: &KeyName) -> Result<String, Problem> {
        (self.key)(&name.0)
            .filter(|key| !key.is_empty())
            .ok_or_else(|| Problem::MissingKey(name.0.clone()))
    }

    fn token(&self, login: &str) -> Option<String> {
        self.tokens.lock().expect("tokens").get(login).cloned()
    }

    /// Calls `request` with the saved token, and logs in again when there is
    /// none or it is refused.
    async fn with_login(
        &self,
        login: String,
        credentials: Value,
        token_at: &str,
        request: impl Fn(&str) -> RequestBuilder,
    ) -> Result<Value, Problem> {
        if let Some(token) = self.token(&login) {
            match fetch(request(&token)).await {
                Err(Problem::Refused) => {}
                result => return result,
            }
        }
        let answer = match fetch(self.http.post(&login).json(&credentials)).await {
            // PocketBase, under Beszel, says this for a wrong password.
            Err(Problem::Unexpected(status)) if status.starts_with("400") => {
                return Err(Problem::Refused)
            }
            answer => answer?,
        };
        let token = at(&answer, token_at)?.as_str().ok_or(Problem::Refused)?;
        self.tokens
            .lock()
            .expect("tokens")
            .insert(login, token.to_string());
        fetch(request(token)).await
    }

    /// `None` for the widgets fed by Glances.
    pub async fn read(&self, widget: &Widget) -> Option<Figures> {
        Some(match widget {
            Widget::Beszel {
                url,
                user,
                password,
                system,
            } => self.beszel(url, user, password, system).await,
            Widget::Arcane {
                url,
                key,
                environment,
            } => self.arcane(url, key, environment).await,
            Widget::UptimeKuma {
                url,
                status_page,
                monitor: None,
            } => self.uptime_kuma(url, status_page).await,
            Widget::UptimeKuma {
                url,
                status_page,
                monitor: Some(monitor),
            } => self.kuma_monitor(url, status_page, *monitor).await,
            Widget::Host { part } => host::read(self.host_file().as_deref(), now())
                .and_then(|facts| host::figures(&facts, *part, now())),
            Widget::Scrutiny { url } => self.scrutiny(url).await,
            Widget::PiHole { url, password } => self.pi_hole(url, password).await,
            Widget::Speedtest { url, key } => self.speedtest(url, key).await,
            Widget::Immich { url, key } => self.immich(url, key).await,
            Widget::Nextcloud { url, key } => self.nextcloud(url, key).await,
            Widget::HomeAssistant { url, key } => self.home_assistant(url, key).await,
            Widget::NextDns { url, key, profile } => self.next_dns(url, key, profile).await,
            Widget::Cloudflare { url, key, account } => self.cloudflare(url, key, account).await,
            Widget::Json { url, fields } => {
                fetch(self.http.get(url.clone())).await.and_then(|answer| {
                    fields
                        .iter()
                        .map(|field| {
                            let value = at(&answer, &field.pointer)?.clone();
                            Ok(figure(&field.label, value, field.format))
                        })
                        .collect()
                })
            }
            Widget::Temperature { .. } | Widget::Network { .. } => return None,
        })
    }

    async fn beszel(&self, url: &Url, user: &KeyName, password: &KeyName, system: &str) -> Figures {
        let credentials = json!({"identity": self.key(user)?, "password": self.key(password)?});
        let login = address(url, "/api/collections/_superusers/auth-with-password");
        let list = address(url, "/api/collections/systems/records?perPage=500");
        let answer = self
            .with_login(login.clone(), credentials, "/token", |token| {
                self.http.get(&list).bearer_auth(token)
            })
            .await?;
        let systems = at(&answer, "/items")?.as_array().cloned();
        let systems = systems.unwrap_or_default();
        if systems.is_empty() {
            // Beszel answers with an empty list when the token has expired.
            self.tokens.lock().expect("tokens").remove(&login);
        }
        let found = systems
            .iter()
            .find(|item| item["name"] == system)
            .ok_or_else(|| Problem::Unexpected(format!("no system is called {system}")))?;
        let mut figures = vec![
            figure("status", at(found, "/status")?.clone(), Format::Text),
            figure("cpu", number(found, "/info/cpu")?, Format::Percent),
            figure("memory", number(found, "/info/mp")?, Format::Percent),
            figure("disk", number(found, "/info/dp")?, Format::Percent),
        ];
        figures.extend(extras(
            found,
            &[
                ("load", "/info/la/0", Format::Number),
                ("temperature", "/info/dt", Format::Celsius),
                ("network", "/info/bb", Format::ByteRate),
                ("uptime", "/info/u", Format::Seconds),
            ],
        ));
        Ok(figures)
    }

    async fn arcane(&self, url: &Url, key: &KeyName, environment: &str) -> Figures {
        let key = self.key(key)?;
        let get = |path: &str| {
            let url = address(url, &format!("/api/agents/{environment}/{path}"));
            fetch(self.http.get(url).header("X-API-Key", &key))
        };
        let (containers, updates) =
            tokio::try_join!(get("containers/counts"), get("images/updates/summary"))?;
        let mut figures = vec![
            figure(
                "running",
                number(&containers, "/data/runningContainers")?,
                Format::Number,
            ),
            figure(
                "stopped",
                number(&containers, "/data/stoppedContainers")?,
                Format::Number,
            ),
            figure(
                "updates",
                number(&updates, "/data/imagesWithUpdates")?,
                Format::Number,
            ),
        ];
        figures.extend(extras(
            &containers,
            &[
                ("total", "/data/totalContainers", Format::Number),
                ("unhealthy", "/data/unhealthyContainers", Format::Number),
            ],
        ));
        figures.extend(extras(
            &updates,
            &[("images", "/data/totalImages", Format::Number)],
        ));
        Ok(figures)
    }

    async fn uptime_kuma(&self, url: &Url, page: &str) -> Figures {
        let path = format!("/api/status-page/heartbeat/{page}");
        let answer = fetch(self.http.get(address(url, &path))).await?;
        let beats = at(&answer, "/heartbeatList")?.as_object();
        let last = beats.into_iter().flatten().filter_map(|(_, beats)| {
            beats
                .as_array()
                .and_then(|beats| beats.last())
                .and_then(|beat| beat["status"].as_u64())
        });
        // 0 down, 1 up, 2 being tried again, 3 in maintenance.
        let mut counts = [0; 4];
        for status in last {
            if let Some(count) = counts.get_mut(status as usize) {
                *count += 1;
            }
        }
        let [down, up, pending, maintenance] = counts;
        let uptimes: Vec<f64> = at(&answer, "/uptimeList")?
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(_, uptime)| uptime.as_f64())
            .collect();
        let mut figures = vec![
            figure("up", up, Format::Number),
            figure("down", down, Format::Number),
        ];
        if !uptimes.is_empty() {
            let average = uptimes.iter().sum::<f64>() / uptimes.len() as f64;
            figures.push(figure("uptime", average * 100.0, Format::Percent));
        }
        figures.extend(extras(
            &json!({"pending": pending, "maintenance": maintenance}),
            &[
                ("pending", "/pending", Format::Number),
                ("maintenance", "/maintenance", Format::Number),
            ],
        ));
        Ok(figures)
    }

    async fn scrutiny(&self, url: &Url) -> Figures {
        let (summary, settings) = tokio::try_join!(
            fetch(self.http.get(address(url, "/api/summary"))),
            fetch(self.http.get(address(url, "/api/settings")))
        )?;
        // Which checks count, SMART (1), Scrutiny's own (2) or both (3): the
        // same bits say which ones a disk has failed.
        let counted = number(&settings, "/settings/metrics/status_threshold")? as u64;
        let disks = at(&summary, "/data/summary")?.as_object();
        let (mut passed, mut failed, mut unknown) = (0, 0, 0);
        for (_, disk) in disks.into_iter().flatten() {
            if disk["device"]["archived"] == true {
                continue;
            }
            if disk["smart"].is_null() {
                unknown += 1;
            } else if disk["device"]["device_status"].as_u64().unwrap_or(0) & counted == 0 {
                passed += 1;
            } else {
                failed += 1;
            }
        }
        Ok(vec![
            figure("passed", passed, Format::Number),
            figure("failed", failed, Format::Number),
            figure("unknown", unknown, Format::Number),
        ])
    }

    async fn pi_hole(&self, url: &Url, password: &KeyName) -> Figures {
        let credentials = json!({"password": self.key(password)?});
        let summary = address(url, "/api/stats/summary");
        let answer = self
            .with_login(
                address(url, "/api/auth"),
                credentials,
                "/session/sid",
                |sid| self.http.get(&summary).header("X-FTL-SID", sid),
            )
            .await?;
        let mut figures = vec![
            figure(
                "queries",
                number(&answer, "/queries/total")?,
                Format::Number,
            ),
            figure(
                "blocked",
                number(&answer, "/queries/percent_blocked")?,
                Format::Percent,
            ),
            figure(
                "blocklist",
                number(&answer, "/gravity/domains_being_blocked")?,
                Format::Number,
            ),
        ];
        figures.extend(extras(
            &answer,
            &[
                ("blocked-queries", "/queries/blocked", Format::Number),
                ("unique-domains", "/queries/unique_domains", Format::Number),
                ("forwarded", "/queries/forwarded", Format::Number),
                ("cached", "/queries/cached", Format::Number),
                ("clients", "/clients/active", Format::Number),
            ],
        ));
        Ok(figures)
    }

    async fn speedtest(&self, url: &Url, key: &KeyName) -> Figures {
        let latest = address(url, "/api/v1/results/latest");
        let request = self.http.get(latest).bearer_auth(self.key(key)?);
        let answer = fetch(request.header("Accept", "application/json")).await?;
        Ok(vec![
            figure(
                "download",
                number(&answer, "/data/download_bits")?,
                Format::BitRate,
            ),
            figure(
                "upload",
                number(&answer, "/data/upload_bits")?,
                Format::BitRate,
            ),
            figure("ping", number(&answer, "/data/ping")?, Format::Milliseconds),
        ])
    }

    async fn immich(&self, url: &Url, key: &KeyName) -> Figures {
        let request = self.http.get(address(url, "/api/server/statistics"));
        let answer = fetch(request.header("x-api-key", self.key(key)?)).await?;
        let mut figures = vec![
            figure("photos", number(&answer, "/photos")?, Format::Number),
            figure("videos", number(&answer, "/videos")?, Format::Number),
            figure("storage", number(&answer, "/usage")?, Format::Bytes),
        ];
        figures.extend(extras(
            &answer,
            &[
                ("photo-storage", "/usagePhotos", Format::Bytes),
                ("video-storage", "/usageVideos", Format::Bytes),
            ],
        ));
        Ok(figures)
    }

    async fn nextcloud(&self, url: &Url, key: &KeyName) -> Figures {
        let path = "/ocs/v2.php/apps/serverinfo/api/v1/info?format=json";
        let request = self.http.get(address(url, path));
        let answer = fetch(request.header("NC-Token", self.key(key)?)).await?;
        let data = at(&answer, "/ocs/data")?;
        let mut figures = vec![
            figure(
                "free-space",
                number(data, "/nextcloud/system/freespace")?,
                Format::Bytes,
            ),
            figure(
                "active-users",
                number(data, "/activeUsers/last24hours")?,
                Format::Number,
            ),
            figure(
                "files",
                number(data, "/nextcloud/storage/num_files")?,
                Format::Number,
            ),
        ];
        figures.extend(extras(
            data,
            &[
                ("users", "/nextcloud/storage/num_users", Format::Number),
                ("shares", "/nextcloud/shares/num_shares", Format::Number),
            ],
        ));
        // Without the host reader the block shows what Nextcloud says.
        if let Ok(facts) = host::read(self.host_file().as_deref(), now()) {
            figures.extend(host::nextcloud_backup(&facts, now()));
        }
        Ok(figures)
    }

    /// The active zones, and the tunnels that serve or not.
    async fn cloudflare(&self, url: &Url, key: &KeyName, account: &str) -> Figures {
        let key = self.key(key)?;
        let get = |path: String| fetch(self.http.get(address(url, &path)).bearer_auth(&key));
        let (zones, tunnels) = tokio::join!(
            get(format!("/zones?account.id={account}&per_page=50")),
            get(format!(
                "/accounts/{account}/cfd_tunnel?is_deleted=false&per_page=1000"
            )),
        );
        let (zones, tunnels) = (zones?, tunnels?);
        let statuses = |answer: &Value| -> Result<Vec<String>, Problem> {
            let rows = at(answer, "/result")?
                .as_array()
                .cloned()
                .unwrap_or_default();
            Ok(rows
                .iter()
                .filter_map(|row| row["status"].as_str().map(String::from))
                .collect())
        };
        let (zones, tunnels) = (statuses(&zones)?, statuses(&tunnels)?);
        let count = |list: &[String], wanted: &[&str]| {
            list.iter().filter(|s| wanted.contains(&s.as_str())).count()
        };
        // "inactive" is a tunnel never started: not a failure.
        let down = count(&tunnels, &["down", "degraded"]);
        Ok(vec![
            figure("zones", count(&zones, &["active"]), Format::Number),
            figure("tunnels", count(&tunnels, &["healthy"]), Format::Number),
            Figure {
                alert: down > 0,
                ..figure("tunnels-down", down, Format::Number)
            },
        ])
    }

    /// The queries of the last day, by what NextDNS did with them.
    async fn next_dns(&self, url: &Url, key: &KeyName, profile: &str) -> Figures {
        let path = format!("/profiles/{profile}/analytics/status?from=-1d");
        let request = self
            .http
            .get(address(url, &path))
            .header("X-Api-Key", self.key(key)?);
        let answer = fetch(request).await?;
        let rows = at(&answer, "/data")?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let count = |wanted: Option<&str>| -> f64 {
            rows.iter()
                .filter(|row| wanted.is_none_or(|wanted| row["status"] == wanted))
                .filter_map(|row| row["queries"].as_f64())
                .sum()
        };
        let (queries, blocked) = (count(None), count(Some("blocked")));
        let mut figures = vec![
            figure("queries", queries, Format::Number),
            figure("blocked", blocked, Format::Number),
        ];
        if queries > 0.0 {
            figures.push(Figure {
                extra: true,
                ..figure("blocked-share", blocked / queries * 100.0, Format::Percent)
            });
        }
        Ok(figures)
    }

    /// The host reader's facts, when its file is there and recent.
    pub fn host(&self) -> Option<host::Facts> {
        host::read(self.host_file().as_deref(), now()).ok()
    }

    /// The number and name of each site on a status page of Uptime Kuma.
    pub async fn kuma_sites(&self, url: &Url, page: &str) -> Result<Vec<(u64, String)>, Problem> {
        let answer = fetch(
            self.http
                .get(address(url, &format!("/api/status-page/{page}"))),
        )
        .await?;
        let groups = at(&answer, "/publicGroupList")?
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(groups
            .iter()
            .filter_map(|group| group["monitorList"].as_array())
            .flatten()
            .filter_map(|site| Some((site["id"].as_u64()?, site["name"].as_str()?.to_string())))
            .collect())
    }

    /// The content of the host reader's file, when it is there.
    fn host_file(&self) -> Option<String> {
        let path = (self.key)("LUS_DESK_HOST").unwrap_or_else(|| host::FILE.into());
        std::fs::read_to_string(&path)
            .inspect_err(|error| tracing::debug!(%error, path, "[developer] No host file"))
            .ok()
    }

    async fn kuma_monitor(&self, url: &Url, page: &str, monitor: u64) -> Figures {
        let path = format!("/api/status-page/heartbeat/{page}");
        let answer = fetch(self.http.get(address(url, &path))).await?;
        let beat = at(&answer, &format!("/heartbeatList/{monitor}"))
            .map_err(|_| Problem::Unexpected(format!("no monitor {monitor} on the page {page}")))?
            .as_array()
            .and_then(|beats| beats.last())
            .ok_or_else(|| Problem::Unexpected(format!("monitor {monitor} has no check yet")))?;
        // 0 down, 1 up, 2 being tried again, 3 in maintenance.
        let status = match beat["status"].as_u64() {
            Some(0) => "down",
            Some(1) => "up",
            Some(2) => "pending",
            _ => "maintenance",
        };
        let mut figures = vec![Figure {
            alert: status == "down",
            ..figure("status", status, Format::Text)
        }];
        if let Some(ping) = beat["ping"].as_f64() {
            figures.push(figure("ping", ping, Format::Milliseconds));
        }
        let uptime = answer.pointer(&format!("/uptimeList/{monitor}_24"));
        if let Some(uptime) = uptime.and_then(Value::as_f64) {
            figures.push(figure("uptime", uptime * 100.0, Format::Percent));
        }
        Ok(figures)
    }

    async fn home_assistant(&self, url: &Url, key: &KeyName) -> Figures {
        const TEMPLATE: &str = "{% set ns = namespace(out={}) %}\
            {% for d, on in [('person', 'home'), ('light', 'on'), ('switch', 'on')] %}\
            {% set ns.out = dict(ns.out, **{d: [states[d] | selectattr('state', 'eq', on) | list | count, states[d] | list | count]}) %}\
            {% endfor %}{{ ns.out | to_json }}";
        let request = self.http.post(address(url, "/api/template"));
        let answer = fetch(
            request
                .bearer_auth(self.key(key)?)
                .json(&json!({"template": TEMPLATE})),
        )
        .await?;
        [
            ("people-home", "person"),
            ("lights-on", "light"),
            ("switches-on", "switch"),
        ]
        .into_iter()
        .map(|(label, domain)| {
            let on = number(&answer, &format!("/{domain}/0"))?;
            let all = number(&answer, &format!("/{domain}/1"))?;
            Ok(figure(label, format!("{on} / {all}"), Format::Text))
        })
        .collect()
    }
}

#[cfg(test)]
mod tests;
