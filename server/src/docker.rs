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

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Container {
    names: Vec<String>,
    state: String,
    /// Such as `Up 3 days (healthy)`.
    status: String,
}

pub type States = HashMap<String, ContainerState>;

pub async fn read(http: &reqwest::Client, address: &str) -> reqwest::Result<States> {
    let url = format!("{}/containers/json?all=true", address.trim_end_matches('/'));
    let answer = http.get(url).send().await?.error_for_status()?;
    Ok(states(answer.json().await?))
}

fn states(containers: Vec<Container>) -> States {
    containers
        .into_iter()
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
            let names = container.names.into_iter();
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
        let states = states(serde_json::from_str(list).expect("containers"));
        assert_eq!(states["a"], ContainerState::Running);
        assert_eq!(states["b"], ContainerState::Unhealthy);
        assert_eq!(states["c"], ContainerState::Starting);
        assert_eq!(states["d"], ContainerState::Stopped);
        assert_eq!(states["e"], ContainerState::Running);
        assert_eq!(states["f"], ContainerState::Starting);
    }
}
