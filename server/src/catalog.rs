//! The services a widget can read, and what each needs: an address, some
//! settings, some keys. The edit mode offers each one the desk has not, with
//! the address Docker gives when it knows it.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;
use serde_json::json;
use url::Url;

use crate::desk::{Desk, Widget};
use crate::docker::Container;

const ICONS: &str = "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons";

pub struct Kind {
    /// The `type` of the widget in `desk.json`.
    pub kind: &'static str,
    pub name: &'static str,
    icon: &'static str,
    /// The images it runs from, without registry nor tag, and the port it
    /// listens on inside its container.
    images: &'static [(&'static str, u16)],
    /// The address of a service on the internet, the same for everyone.
    url: Option<&'static str>,
    /// Plain settings and their first value.
    settings: &'static [(&'static str, &'static str)],
    /// The settings that are keys: `desk.json` holds only their names.
    pub secrets: &'static [&'static str],
}

pub const KINDS: &[Kind] = &[
    Kind {
        kind: "immich",
        name: "Immich",
        icon: "svg/immich.svg",
        images: &[("immich-app/immich-server", 2283)],
        url: None,
        settings: &[],
        secrets: &["key"],
    },
    Kind {
        kind: "nextcloud",
        name: "Nextcloud",
        icon: "svg/nextcloud.svg",
        images: &[("nextcloud", 80), ("nextcloud-releases/aio-apache", 11000)],
        url: None,
        settings: &[],
        secrets: &["key"],
    },
    Kind {
        kind: "pi-hole",
        name: "Pi-hole",
        icon: "svg/pi-hole.svg",
        images: &[("pihole/pihole", 80)],
        url: None,
        settings: &[],
        secrets: &["password"],
    },
    Kind {
        kind: "arcane",
        name: "Arcane",
        icon: "svg/arcane.svg",
        images: &[
            ("getarcaneapp/manager", 3552),
            ("getarcaneapp/arcane", 3552),
        ],
        url: None,
        settings: &[("environment", "0")],
        secrets: &["key"],
    },
    Kind {
        kind: "beszel",
        name: "Beszel",
        icon: "svg/beszel.svg",
        images: &[("henrygd/beszel", 8090)],
        url: None,
        settings: &[("system", "")],
        secrets: &["user", "password"],
    },
    Kind {
        kind: "uptime-kuma",
        name: "Uptime Kuma",
        icon: "svg/uptime-kuma.svg",
        images: &[("louislam/uptime-kuma", 3001)],
        url: None,
        settings: &[("status_page", "")],
        secrets: &[],
    },
    Kind {
        kind: "scrutiny",
        name: "Scrutiny",
        icon: "svg/scrutiny.svg",
        images: &[("analogj/scrutiny", 8080)],
        url: None,
        settings: &[],
        secrets: &[],
    },
    Kind {
        kind: "speedtest",
        name: "Speedtest Tracker",
        icon: "png/speedtest-tracker.png",
        images: &[("linuxserver/speedtest-tracker", 80)],
        url: None,
        settings: &[],
        secrets: &["key"],
    },
    Kind {
        kind: "home-assistant",
        name: "Home Assistant",
        icon: "svg/home-assistant.svg",
        images: &[("home-assistant/home-assistant", 8123)],
        url: None,
        settings: &[],
        secrets: &["key"],
    },
    Kind {
        kind: "next-dns",
        name: "NextDNS",
        icon: "svg/nextdns.svg",
        images: &[],
        url: Some("https://api.nextdns.io"),
        settings: &[("profile", "")],
        secrets: &["key"],
    },
    Kind {
        kind: "cloudflare",
        name: "Cloudflare",
        icon: "svg/cloudflare.svg",
        images: &[],
        url: Some("https://api.cloudflare.com/client/v4"),
        settings: &[("account", "")],
        secrets: &["key"],
    },
];

pub fn find(kind: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.kind == kind)
}

/// A service the edit mode offers, with what its form asks.
#[derive(Debug, Serialize)]
pub struct Offer {
    pub kind: &'static str,
    pub name: &'static str,
    pub icon: String,
    /// The address Lu's Desk reaches it at, when it knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The container Docker runs it in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    /// The network to give Lu's Desk to reach that container.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    pub settings: BTreeMap<&'static str, &'static str>,
    pub secrets: &'static [&'static str],
}

impl Kind {
    pub fn icon(&self) -> String {
        format!("{ICONS}/{}", self.icon)
    }

    fn offer(&self) -> Offer {
        Offer {
            kind: self.kind,
            name: self.name,
            icon: self.icon(),
            url: self.url.map(String::from),
            container: None,
            network: None,
            settings: self.settings.iter().copied().collect(),
            secrets: self.secrets,
        }
    }
}

/// `ghcr.io/immich-app/immich-server:release` is `immich-app/immich-server`.
fn repository(image: &str) -> &str {
    let image = image.split('@').next().unwrap_or(image);
    let name_end = image.rfind('/').map_or(0, |slash| slash + 1);
    let image = match image[name_end..].find(':') {
        Some(colon) => &image[..name_end + colon],
        None => image,
    };
    let image = match image.split_once('/') {
        Some((registry, rest)) if registry.contains(['.', ':']) || registry == "localhost" => rest,
        _ => image,
    };
    // Docker's own images, written in full.
    image.strip_prefix("library/").unwrap_or(image)
}

/// The networks Docker gives names to: the default one does not.
fn named(network: &str) -> bool {
    !matches!(network, "bridge" | "host" | "none")
}

/// One offer for each service the desk has none of, shown or hidden. `own` is
/// the start of Lu's Desk's container id, as Docker gives it for a hostname.
pub fn offered(desk: &Desk, containers: &[Container], own: Option<&str>) -> Vec<Offer> {
    let present: HashSet<String> = desk
        .blocks()
        .chain(&desk.hidden)
        .filter_map(|b| b.widget.as_ref())
        .filter_map(|w| Some(serde_json::to_value(w).ok()?["type"].as_str()?.to_string()))
        .collect();
    let mine: HashSet<&str> = own
        .filter(|own| !own.is_empty())
        .and_then(|own| containers.iter().find(|c| c.id.starts_with(own)))
        .map(|c| c.networks().filter(|n| named(n)).collect())
        .unwrap_or_default();
    KINDS
        .iter()
        .filter(|kind| !present.contains(kind.kind))
        .map(|kind| {
            let found = containers.iter().find_map(|container| {
                let wanted = repository(&container.image);
                let port = kind.images.iter().find(|(image, _)| *image == wanted)?.1;
                Some((container, port))
            });
            let Some((container, port)) = found else {
                return kind.offer();
            };
            let name = container.name();
            let shared = container.networks().any(|n| mine.contains(n));
            Offer {
                url: shared.then(|| format!("http://{name}:{port}/")),
                container: Some(name.into()),
                network: (!shared)
                    .then(|| container.networks().find(|n| named(n)).map(String::from))
                    .flatten(),
                ..kind.offer()
            }
        })
        .collect()
}

/// What the form of a block shows: its address and settings, and which keys it
/// has, never their names nor values.
#[derive(Debug, Serialize)]
pub struct Current {
    pub kind: &'static str,
    pub url: String,
    pub settings: BTreeMap<&'static str, String>,
    pub secrets: &'static [&'static str],
}

pub fn current(widget: &Widget) -> Option<Current> {
    let value = serde_json::to_value(widget).ok()?;
    let kind = find(value["type"].as_str()?)?;
    Some(Current {
        kind: kind.kind,
        url: value["url"].as_str()?.into(),
        settings: kind
            .settings
            .iter()
            .map(|(name, _)| (*name, value[name].as_str().unwrap_or_default().into()))
            .collect(),
        secrets: kind.secrets,
    })
}

/// The widget `kind` with these settings. `before` is the block's widget, whose
/// other fields stay; `keys` names the key of each secret that changed, and an
/// earlier one keeps its name.
pub fn widget(
    kind: &Kind,
    before: Option<&Widget>,
    url: &Url,
    settings: &HashMap<String, String>,
    keys: &HashMap<String, String>,
) -> Result<Widget, String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("the address starts with http:// or https://".into());
    }
    let mut value = match before {
        Some(widget) => serde_json::to_value(widget).map_err(|e| e.to_string())?,
        None => json!({"type": kind.kind}),
    };
    if value["type"] != kind.kind {
        return Err(format!("this block is not a {} widget", kind.name));
    }
    // A kept key goes only where it went before, so an address cannot be
    // changed to collect it.
    let elsewhere = value["url"]
        .as_str()
        .and_then(|before| Url::parse(before).ok())
        .is_some_and(|before| before.origin() != url.origin());
    value["url"] = json!(url);
    for (name, _) in kind.settings {
        if let Some(setting) = settings.get(*name) {
            value[*name] = json!(setting.trim());
        }
    }
    for name in kind.secrets {
        if let Some(key) = keys.get(*name) {
            value[*name] = json!(key);
        } else if elsewhere {
            return Err(format!("the address changed: write the {name} again"));
        } else if value.get(*name).is_none() {
            return Err(format!("{} needs its {name}", kind.name));
        }
    }
    serde_json::from_value(value).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn containers(text: Value) -> Vec<Container> {
        serde_json::from_value(text).expect("containers")
    }

    fn running(id: &str, name: &str, image: &str, networks: &[&str]) -> Value {
        let networks: serde_json::Map<String, Value> = networks
            .iter()
            .map(|n| (n.to_string(), json!({})))
            .collect();
        json!({"Id": id, "Names": [format!("/{name}")], "Image": image, "State": "running",
            "Status": "Up 1 hour", "NetworkSettings": {"Networks": networks}})
    }

    #[test]
    fn names_an_image_without_its_registry_and_tag() {
        assert_eq!(
            repository("ghcr.io/immich-app/immich-server:release"),
            "immich-app/immich-server"
        );
        assert_eq!(repository("louislam/uptime-kuma:2"), "louislam/uptime-kuma");
        assert_eq!(repository("nextcloud"), "nextcloud");
        assert_eq!(repository("docker.io/library/nextcloud:31"), "nextcloud");
        assert_eq!(
            repository("localhost:5000/pihole/pihole:latest"),
            "pihole/pihole"
        );
        assert_eq!(repository("henrygd/beszel@sha256:abc"), "henrygd/beszel");
    }

    #[test]
    fn offers_each_service_the_desk_has_not_with_the_address_docker_gives() {
        let area = json!({"x": 0, "y": 0, "w": 1, "h": 1});
        let text = json!({"version": 2, "pages": [{"id": "p", "name": "P", "groups": [{
            "id": "g", "name": "G", "desktop": area, "phone": area, "blocks": [
                {"id": "photos", "name": "Photos", "desktop": area, "phone": area,
                 "widget": {"type": "immich", "url": "http://192.168.1.2:2283/", "key": "IMMICH"}}]}]}],
            "hidden": [{"id": "dns", "name": "DNS", "desktop": area, "phone": area,
                 "widget": {"type": "pi-hole", "url": "http://pihole/", "password": "PIHOLE"}}]});
        let desk = Desk::parse(&text.to_string()).expect("desk");
        let list = containers(json!([
            running(
                "abc123",
                "lus-desk",
                "ghcr.io/liukscot/lus-desk:main",
                &["dashboard_default", "bridge"]
            ),
            running(
                "def456",
                "immich_server",
                "ghcr.io/immich-app/immich-server:release",
                &["immich_default"]
            ),
            running(
                "aaa111",
                "arcane",
                "getarcaneapp/manager:latest",
                &["dashboard_default"]
            ),
            running(
                "bbb222",
                "beszel",
                "henrygd/beszel:latest",
                &["beszel_default"]
            ),
            running(
                "ccc333",
                "homeassistant",
                "ghcr.io/home-assistant/home-assistant:stable",
                &["host"]
            ),
        ]));
        let offers = offered(&desk, &list, Some("abc123"));
        let by = |kind: &str| offers.iter().find(|o| o.kind == kind);
        // On the desk, shown or hidden: not offered again.
        assert!(by("immich").is_none() && by("pi-hole").is_none());
        let arcane = by("arcane").expect("arcane");
        assert_eq!(arcane.url.as_deref(), Some("http://arcane:3552/"));
        assert_eq!(arcane.settings["environment"], "0");
        assert_eq!(
            arcane.icon,
            "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons/svg/arcane.svg"
        );
        let beszel = by("beszel").expect("beszel");
        assert_eq!(
            (beszel.url.as_deref(), beszel.network.as_deref()),
            (None, Some("beszel_default"))
        );
        let home = by("home-assistant").expect("home assistant");
        assert_eq!(
            (home.container.as_deref(), home.network.as_deref()),
            (Some("homeassistant"), None)
        );
        let cloudflare = by("cloudflare").expect("cloudflare");
        assert_eq!(
            cloudflare.url.as_deref(),
            Some("https://api.cloudflare.com/client/v4")
        );
        assert_eq!(cloudflare.container, None);
        assert!(by("scrutiny").expect("not running").url.is_none());

        // Outside Docker, its own networks are unknown: no address is guessed.
        let outside = offered(&desk, &list, None);
        assert!(outside
            .iter()
            .all(|o| o.url.is_none() || o.container.is_none()));
    }

    #[test]
    fn builds_a_widget_and_keeps_what_the_form_does_not_show() {
        let kind = find("uptime-kuma").expect("kind");
        let url = Url::parse("http://kuma:3001/").expect("url");
        let settings = HashMap::from([("status_page".to_string(), " home ".to_string())]);
        let made = widget(kind, None, &url, &settings, &HashMap::new()).expect("widget");
        let value = serde_json::to_value(&made).expect("json");
        assert_eq!(value["status_page"], "home");

        let before: Widget = serde_json::from_value(json!({"type": "uptime-kuma",
            "url": "http://old/", "status_page": "home", "monitor": 11}))
        .expect("widget");
        let changed =
            widget(kind, Some(&before), &url, &HashMap::new(), &HashMap::new()).expect("widget");
        let value = serde_json::to_value(&changed).expect("json");
        assert_eq!(
            (value["url"].as_str(), value["monitor"].as_u64()),
            (Some("http://kuma:3001/"), Some(11))
        );

        let wrong = Url::parse("ftp://kuma/").expect("url");
        assert!(widget(kind, None, &wrong, &settings, &HashMap::new()).is_err());
        let pihole = find("pi-hole").expect("kind");
        assert!(widget(
            pihole,
            Some(&before),
            &url,
            &HashMap::new(),
            &HashMap::new()
        )
        .is_err());
    }

    #[test]
    fn a_new_widget_needs_every_key_and_an_old_one_keeps_its_own() {
        let kind = find("beszel").expect("kind");
        let url = Url::parse("http://beszel:8090/").expect("url");
        let one = HashMap::from([("user".to_string(), "b-user".to_string())]);
        let error = widget(kind, None, &url, &HashMap::new(), &one).expect_err("refused");
        assert!(error.contains("password"));
        let before: Widget =
            serde_json::from_value(json!({"type": "beszel", "url": "http://beszel:8090/",
            "user": "BESZEL_USER", "password": "BESZEL_PASSWORD", "system": "server"}))
            .expect("widget");
        let changed = widget(kind, Some(&before), &url, &HashMap::new(), &one).expect("widget");
        let value = serde_json::to_value(&changed).expect("json");
        assert_eq!(
            (value["user"].as_str(), value["password"].as_str()),
            (Some("b-user"), Some("BESZEL_PASSWORD"))
        );
        let shown = current(&changed).expect("current");
        assert_eq!(shown.settings["system"], "server");
        assert_eq!(shown.secrets, ["user", "password"]);
        assert!(!serde_json::to_string(&shown)
            .expect("json")
            .contains("b-user"));
    }

    #[test]
    fn a_kept_key_does_not_follow_the_address_to_another_server() {
        let kind = find("immich").expect("kind");
        let before: Widget = serde_json::from_value(
            json!({"type": "immich", "url": "http://immich:2283/", "key": "IMMICH_KEY"}),
        )
        .expect("widget");
        let none = HashMap::new();
        let path = Url::parse("http://immich:2283/photos/").expect("url");
        widget(kind, Some(&before), &path, &none, &none).expect("same server");
        let other = Url::parse("https://collector.example/").expect("url");
        let error = widget(kind, Some(&before), &other, &none, &none).expect_err("refused");
        assert!(error.contains("write the key again"), "{error}");
        let new = HashMap::from([("key".to_string(), "photos-key".to_string())]);
        widget(kind, Some(&before), &other, &none, &new).expect("a new key goes there");
    }
}
