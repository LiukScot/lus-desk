//! The widgets the server finds by itself. The edit mode offers them among the
//! hidden blocks, as the widget gallery of iOS offers every widget: one put on a
//! page becomes a block of `desk.json`, the others are never saved.

use std::collections::HashSet;

use url::Url;

use crate::desk::{Area, Block, Desk, HostPart, NetworkUnit, Widget};

/// Room for a few figures or a small chart, on a computer and on a phone.
const SIZE: Area = Area {
    x: 0,
    y: 0,
    w: 4,
    h: 2,
};
const ICONS: &str = "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons";

fn block(id: String, name: &str, widget: Widget) -> Block {
    Block {
        id,
        name: name.into(),
        desktop: SIZE,
        phone: SIZE,
        link: None,
        icon: None,
        icon_light: None,
        container: None,
        widget: Some(widget),
        figures: None,
    }
}

fn icon(address: &str) -> Option<Url> {
    Url::parse(address).ok()
}

/// The logo for the dark theme and the one for the light theme.
fn logos(part: HostPart) -> (String, Option<String>) {
    let pair = |name: &str| {
        (
            format!("{ICONS}/svg/{name}-light.svg"),
            Some(format!("{ICONS}/svg/{name}.svg")),
        )
    };
    match part {
        HostPart::Backup => pair("borgmatic"),
        HostPart::Updates => pair("cockpit"),
        HostPart::Tailscale => pair("tailscale"),
        HostPart::Fail2ban => (format!("{ICONS}/png/fail2ban.png"), None),
        HostPart::Clamav => (
            "https://cdn.jsdelivr.net/gh/selfhst/icons/svg/clamav.svg".into(),
            None,
        ),
        // No logo of its own: a disk.
        HostPart::Raid => (
            "https://api.iconify.design/lucide/hard-drive.svg?color=%23ffffff".into(),
            Some("https://api.iconify.design/lucide/hard-drive.svg?color=%23000000".into()),
        ),
    }
}

pub fn host(parts: &[HostPart]) -> Vec<Block> {
    parts
        .iter()
        .map(|&part| {
            let (id, name) = match part {
                HostPart::Backup => ("host-backup", "borgmatic"),
                HostPart::Raid => ("host-raid", "RAID"),
                HostPart::Updates => ("host-updates", "Updates"),
                HostPart::Fail2ban => ("host-fail2ban", "fail2ban"),
                HostPart::Clamav => ("host-clamav", "ClamAV"),
                HostPart::Tailscale => ("host-tailscale", "Tailscale"),
            };
            let (dark, light) = logos(part);
            Block {
                icon: icon(&dark),
                icon_light: light.as_deref().and_then(icon),
                ..block(id.into(), name, Widget::Host { part })
            }
        })
        .collect()
}

/// A letter, digit or dash for each character, so an id stays readable.
fn slug(name: &str) -> String {
    let dashed: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    dashed
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// A Lucide icon, white for the dark theme and black for the light one.
fn drawn(name: &str) -> (Option<Url>, Option<Url>) {
    let colored = |color: &str| {
        icon(&format!(
            "https://api.iconify.design/lucide/{name}.svg?color=%23{color}"
        ))
    };
    (colored("ffffff"), colored("000000"))
}

/// What a sensor measures, from the name its driver gives: `Tctl` is the CPU
/// of an AMD, `edge` its GPU, `r8169_0_100:00 0` a Realtek network card.
/// Others keep their own name.
fn sensor_name(label: &str) -> &str {
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| label.starts_with(p));
    match () {
        () if starts(&["Tctl", "Tdie", "Tccd", "Package id", "coretemp"]) => "CPU",
        () if starts(&["edge", "junction"]) => "GPU",
        () if label == "Composite" => "NVMe",
        () if starts(&["mt7", "iwlwifi", "ath1", "rtw"]) => "Wi-Fi",
        () if starts(&["r8169", "e1000", "igb", "igc"]) => "Ethernet",
        () => label,
    }
}

/// One block for each sensor and each network interface Glances gave. Two
/// sensors of the same kind are numbered: Ethernet 1, Ethernet 2.
pub fn glances<'a>(series: impl Iterator<Item = &'a str>) -> Vec<Block> {
    let series: Vec<&str> = series.collect();
    let sensors: Vec<&str> = series
        .iter()
        .filter_map(|name| name.strip_prefix("temperature:"))
        .collect();
    let mut found = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for sensor in &sensors {
        let kind = sensor_name(sensor);
        let name = match sensors.iter().filter(|s| sensor_name(s) == kind).count() {
            1 => kind.to_string(),
            _ => {
                seen.push(kind);
                format!("{kind} {}", seen.iter().filter(|k| **k == kind).count())
            }
        };
        let widget = Widget::Temperature {
            sensors: vec![(*sensor).into()],
        };
        let (icon, icon_light) = drawn("thermometer");
        found.push(Block {
            icon,
            icon_light,
            ..block(format!("temperature-{}", slug(sensor)), &name, widget)
        });
    }
    for interface in series
        .iter()
        .filter_map(|name| name.strip_prefix("received:"))
    {
        let widget = Widget::Network {
            interface: interface.into(),
            unit: NetworkUnit::default(),
        };
        let (icon, icon_light) = drawn("network");
        let name = match interface {
            "tailscale0" => "Tailscale",
            other => other,
        };
        found.push(Block {
            icon,
            icon_light,
            ..block(format!("network-{}", slug(interface)), name, widget)
        });
    }
    found
}

/// One block for each site of the status page the desk already reads. A site
/// takes the logo of the desk's block whose name starts its own, as Pi-hole for
/// Pi-hole DNS; the others take Uptime Kuma's.
pub fn kuma(desk: &Desk, url: &Url, page: &str, sites: &[(u64, String)]) -> Vec<Block> {
    let logos: Vec<&Block> = desk
        .blocks()
        .chain(&desk.hidden)
        .filter(|b| b.icon.is_some() && !b.name.is_empty())
        .collect();
    sites
        .iter()
        .map(|(id, name)| {
            let widget = Widget::UptimeKuma {
                url: url.clone(),
                status_page: page.into(),
                monitor: Some(*id),
            };
            let lower = name.to_lowercase();
            let logo = logos
                .iter()
                .filter(|b| lower.starts_with(&b.name.to_lowercase()))
                .max_by_key(|b| b.name.len());
            let (icon, icon_light) = match logo {
                Some(b) => (b.icon.clone(), b.icon_light.clone()),
                None => (icon(&format!("{ICONS}/svg/uptime-kuma.svg")), None),
            };
            Block {
                icon,
                icon_light,
                ..block(format!("kuma-{}-{id}", slug(page)), name, widget)
            }
        })
        .collect()
}

/// What `found` adds to the desk: a widget already on it, shown or hidden, is
/// not offered again, under its own id or another.
pub fn offered(desk: &Desk, found: Vec<Block>) -> Vec<Block> {
    let mut ids: HashSet<String> = desk
        .blocks()
        .chain(&desk.hidden)
        .map(|b| b.id.clone())
        .collect();
    let widgets: HashSet<String> = desk
        .blocks()
        .chain(&desk.hidden)
        .filter_map(|b| b.widget.as_ref())
        .map(same)
        .collect();
    found
        .into_iter()
        .filter(|b| {
            let shown = b
                .widget
                .as_ref()
                .is_some_and(|w| widgets.contains(&same(w)));
            !shown && ids.insert(b.id.clone())
        })
        .collect()
}

/// What makes two widgets the same chart or the same figures: a network's unit
/// is only how it is shown.
fn same(widget: &Widget) -> String {
    match widget {
        Widget::Network { interface, .. } => format!("network:{interface}"),
        _ => serde_json::to_string(widget).expect("a widget is JSON"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(blocks: &[Block]) -> Vec<&str> {
        blocks.iter().map(|b| b.id.as_str()).collect()
    }

    #[test]
    fn names_each_part_and_gives_a_logo_for_both_themes() {
        let found = host(&[HostPart::Backup, HostPart::Fail2ban]);
        assert_eq!(ids(&found), ["host-backup", "host-fail2ban"]);
        assert_eq!(found[0].name, "borgmatic");
        let icon = |url: &Option<Url>| {
            url.as_ref()
                .map(Url::as_str)
                .unwrap_or_default()
                .to_string()
        };
        assert!(icon(&found[0].icon).ends_with("borgmatic-light.svg"));
        assert!(icon(&found[0].icon_light).ends_with("borgmatic.svg"));
        assert!(found[1].icon_light.is_none());
    }

    #[test]
    fn names_each_sensor_by_what_it_measures_and_numbers_twins() {
        // The sensors and interfaces of a real computer, as Glances names them.
        let series = [
            "temperature:Composite",
            "temperature:Sensor (mean)",
            "temperature:Tctl",
            "temperature:edge",
            "temperature:mt7921_phy0 0",
            "temperature:r8169_0_100:00 0",
            "temperature:r8169_0_200:00 0",
            "received:enp2s0",
            "sent:enp2s0",
            "received:tailscale0",
        ];
        let found = glances(series.into_iter());
        let names: Vec<&str> = found.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "NVMe",
                "Sensor (mean)",
                "CPU",
                "GPU",
                "Wi-Fi",
                "Ethernet 1",
                "Ethernet 2",
                "enp2s0",
                "Tailscale"
            ]
        );
        assert_eq!(found[5].id, "temperature-r8169-0-100-00-0");
        let icon = |b: &Block| {
            b.icon
                .as_ref()
                .map(Url::as_str)
                .unwrap_or_default()
                .to_string()
        };
        assert!(icon(&found[0]).contains("thermometer"));
        assert!(icon(&found[7]).contains("network"));
        assert!(found.iter().all(|b| b.icon_light.is_some()));
    }

    #[test]
    fn a_site_takes_the_logo_of_the_block_it_is_about() {
        let area = serde_json::json!({"x": 0, "y": 0, "w": 1, "h": 1});
        let logo = |name: &str| format!("https://logos.example/{name}.svg");
        let text = serde_json::json!({"version": 2, "pages": [{"id": "p", "name": "P", "groups": [{
        "id": "g", "name": "G", "desktop": area, "phone": area, "blocks": [
            {"id": "pi", "name": "Pi", "desktop": area, "phone": area, "icon": logo("pi")},
            {"id": "pihole", "name": "Pi-hole", "desktop": area, "phone": area, "icon": logo("pihole")},
            {"id": "modem", "name": "Vodafone Station", "desktop": area, "phone": area},
        ]}]}]});
        let desk = Desk::parse(&text.to_string()).expect("desk");
        let url = Url::parse("http://kuma:3001/").expect("url");
        let sites = [
            (3, "Pi-hole DNS".to_string()),
            (4, "Vodafone Station".to_string()),
        ];
        let found = kuma(&desk, &url, "home", &sites);
        assert_eq!(ids(&found), ["kuma-home-3", "kuma-home-4"]);
        assert_eq!(found[0].name, "Pi-hole DNS");
        let icon = |b: &Block| {
            b.icon
                .as_ref()
                .map(Url::as_str)
                .unwrap_or_default()
                .to_string()
        };
        // The longest name that starts it, not "Pi".
        assert_eq!(icon(&found[0]), logo("pihole"));
        // A block without a logo gives none: Kuma's.
        assert!(icon(&found[1]).ends_with("uptime-kuma.svg"));
        let widget = serde_json::to_value(&found[0].widget).expect("json");
        assert_eq!(widget["monitor"], 3);
    }

    #[test]
    fn leaves_out_what_the_desk_already_has() {
        let area = serde_json::json!({"x": 0, "y": 0, "w": 4, "h": 2});
        let text = serde_json::json!({"version": 2, "pages": [{"id": "p", "name": "P", "groups": [{
            "id": "g", "name": "G", "desktop": area, "phone": area, "blocks": [
                // The same widget under another id.
                {"id": "cpu", "name": "CPU", "desktop": area, "phone": area,
                 "widget": {"type": "temperature", "sensors": ["Tctl"]}},
                // In bits, where the gallery offers bytes.
                {"id": "net", "name": "Net", "desktop": area, "phone": area,
                 "widget": {"type": "network", "interface": "enp2s0", "unit": "bits"}},
            ]}]}],
            "hidden": [{"id": "host-backup", "name": "Backup", "desktop": area, "phone": area}]});
        let desk = Desk::parse(&text.to_string()).expect("desk");
        let mut found = host(&[HostPart::Backup, HostPart::Raid]);
        found.extend(glances(
            ["temperature:Tctl", "temperature:Composite"].into_iter(),
        ));
        found.extend(glances(["temperature:Composite"].into_iter()));
        found.extend(glances(["received:enp2s0"].into_iter()));
        assert_eq!(
            ids(&offered(&desk, found)),
            ["host-raid", "temperature-composite"]
        );
    }
}
