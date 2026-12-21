//! The state of the containers, from a proxy that only lets Docker be read.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContainerState {
    Running,
    Starting,
    Unhealthy,
    Stopped,
    /// No container has this name.
    Missing,
    /// Docker did not answer.
    Unknown,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Container {
    #[serde(default)]
    pub id: String,
    names: Vec<String>,
    /// Such as `ghcr.io/immich-app/immich-server:release`.
    #[serde(default)]
    pub image: String,
    state: String,
    /// Such as `Up 3 days (healthy)`.
    status: String,
    #[serde(default)]
    network_settings: NetworkSettings,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NetworkSettings {
    #[serde(default)]
    networks: HashMap<String, serde_json::Value>,
}

impl Container {
    pub fn name(&self) -> &str {
        self.names
            .first()
            .map_or("", |name| name.trim_start_matches('/'))
    }

    /// The Docker networks it is on, by name; `host` when it uses the host's.
    pub fn networks(&self) -> impl Iterator<Item = &str> {
        self.network_settings.networks.keys().map(String::as_str)
    }
}

pub type States = HashMap<String, ContainerState>;

pub async fn read(http: &reqwest::Client, address: &str) -> reqwest::Result<Vec<Container>> {
    let url = format!("{}/containers/json?all=true", address.trim_end_matches('/'));
    // The proxy closes a connection idle for 10 s, as long as a round: a kept
    // one may close just as it is used again.
    let answer = http
        .get(url)
        .header(reqwest::header::CONNECTION, "close")
        .send()
        .await?;
    answer.error_for_status()?.json().await
}

pub fn states(containers: &[Container]) -> States {
    containers
        .iter()
        .flat_map(|container| {
            let state = match container.state.as_str() {
                "running" if container.status.contains("(unhealthy)") => ContainerState::Unhealthy,
                "running" if container.status.contains("(health: starting)") => {
                    ContainerState::Starting
                }
                "running" => ContainerState::Running,
                "restarting" => ContainerState::Starting,
                _ => ContainerState::Stopped,
            };
            let names = container.names.iter();
            names.map(move |name| (name.trim_start_matches('/').to_string(), state))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_running_container_from_one_in_trouble() {
        let list = r#"[
            {"Names":["/a"],"State":"running","Status":"Up 2 days (healthy)"},
            {"Names":["/b"],"State":"running","Status":"Up 2 days (unhealthy)"},
            {"Names":["/c"],"State":"running","Status":"Up 2 s (health: starting)"},
            {"Names":["/d"],"State":"exited","Status":"Exited (0) 3 days ago"},
            {"Names":["/e"],"State":"running","Status":"Up 1 hour"},
            {"Names":["/f"],"State":"restarting","Status":"Restarting (1)"}
        ]"#;
        let containers: Vec<Container> = serde_json::from_str(list).expect("containers");
        let states = states(&containers);
        assert_eq!(states["a"], ContainerState::Running);
        assert_eq!(states["b"], ContainerState::Unhealthy);
        assert_eq!(states["c"], ContainerState::Starting);
        assert_eq!(states["d"], ContainerState::Stopped);
        assert_eq!(states["e"], ContainerState::Running);
        assert_eq!(states["f"], ContainerState::Starting);
    }
}
