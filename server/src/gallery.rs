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
                HostPart::Backup => ("host-backup", "Backup"),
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

/// One block for each sensor and each network interface Glances gave.
pub fn glances<'a>(series: impl Iterator<Item = &'a str>) -> Vec<Block> {
    let mut found = Vec::new();
    for name in series {
        if let Some(sensor) = name.strip_prefix("temperature:") {
            let widget = Widget::Temperature {
                sensors: vec![sensor.into()],
            };
            found.push(block(
                format!("temperature-{}", slug(sensor)),
                sensor,
                widget,
            ));
        } else if let Some(interface) = name.strip_prefix("received:") {
            let widget = Widget::Network {
                interface: interface.into(),
                unit: NetworkUnit::default(),
            };
            found.push(block(
                format!("network-{}", slug(interface)),
                interface,
                widget,
            ));
        }
    }
    found
}

/// One block for each site of the status page the desk already reads.
pub fn kuma(url: &Url, page: &str, sites: &[(u64, String)]) -> Vec<Block> {
    sites
        .iter()
        .map(|(id, name)| {
            let widget = Widget::UptimeKuma {
                url: url.clone(),
                status_page: page.into(),
                monitor: Some(*id),
            };
            block(format!("kuma-{}-{id}", slug(page)), name, widget)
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
        assert_eq!(found[0].name, "Backup");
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
    fn offers_each_sensor_and_interface_once() {
        let series = [
            "temperature:Tctl",
            "temperature:Sensor (mean)",
            "received:enp2s0",
            "sent:enp2s0",
        ];
        let found = glances(series.into_iter());
        assert_eq!(
            ids(&found),
            [
                "temperature-tctl",
                "temperature-sensor-mean",
                "network-enp2s0"
            ]
        );
        assert_eq!(found[1].name, "Sensor (mean)");
    }

    #[test]
    fn offers_a_block_for_each_site_of_a_page() {
        let url = Url::parse("http://kuma:3001/").expect("url");
        let found = kuma(&url, "home", &[(3, "Vodafone Station".into())]);
        assert_eq!(ids(&found), ["kuma-home-3"]);
        assert_eq!(found[0].name, "Vodafone Station");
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
