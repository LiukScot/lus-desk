//! `desk.json`: the pages, their groups and the blocks inside them.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};
use url::Url;

/// Format 2 added the figures a block shows; format 1 reads the same.
pub const VERSION: u32 = 2;
/// More than any service offers.
const MOST_FIGURES: usize = 40;
const DESKTOP_COLUMNS: u32 = 12;
const PHONE_COLUMNS: u32 = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Desk {
    pub version: u32,
    pub pages: Vec<Page>,
    /// Blocks taken off the pages in edit mode, whole, to be put back.
    #[serde(default)]
    pub hidden: Vec<Block>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub groups: Vec<Group>,
}

/// The width is in columns; the height in quarters of a column, so that the
/// title can take half of one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub desktop: Area,
    pub phone: Area,
    pub blocks: Vec<Block>,
}

/// A block with neither widget nor container is a bookmark.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub id: String,
    pub name: String,
    pub desktop: Area,
    pub phone: Area,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Url>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<Url>,
    /// The logo for the light theme, when the other one is too pale for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_light: Option<Url>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<Widget>,
    /// The labels of the figures shown, in order. Without it the service's
    /// usual ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figures: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// The name of a key, never the key itself, so `desk.json` holds no secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KeyName(pub String);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Widget {
    Beszel {
        url: Url,
        user: KeyName,
        password: KeyName,
        /// The name Beszel shows for the computer.
        system: String,
    },
    Arcane {
        url: Url,
        key: KeyName,
        environment: String,
    },
    UptimeKuma {
        url: Url,
        status_page: String,
        /// One monitor of the page, by the number in its Kuma address, instead
        /// of the count of all.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        monitor: Option<u64>,
    },
    Scrutiny {
        url: Url,
    },
    PiHole {
        url: Url,
        password: KeyName,
    },
    Speedtest {
        url: Url,
        key: KeyName,
    },
    Immich {
        url: Url,
        key: KeyName,
    },
    Nextcloud {
        url: Url,
        key: KeyName,
    },
    HomeAssistant {
        url: Url,
        key: KeyName,
    },
    /// The zones and tunnels of one account.
    Cloudflare {
        url: Url,
        key: KeyName,
        account: String,
    },
    NextDns {
        url: Url,
        key: KeyName,
        profile: String,
    },
    /// Any address that answers with JSON.
    Json {
        url: Url,
        fields: Vec<Field>,
    },
    Temperature {
        sensors: Vec<String>,
    },
    /// The computer itself, from the file of the host reader.
    Host {
        part: HostPart,
    },
    Network {
        interface: String,
        #[serde(default)]
        unit: NetworkUnit,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub label: String,
    /// Where the value is, as a JSON pointer such as `/data/count`.
    pub pointer: String,
    #[serde(default)]
    pub format: Format,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HostPart {
    /// borgmatic, to the Storage Box.
    Backup,
    /// The arrays of `/proc/mdstat` and the weekly `raid-check`.
    Raid,
    /// Packages and firmware.
    Updates,
    Fail2ban,
    /// The age of the ClamAV signatures.
    Clamav,
    Tailscale,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    #[default]
    Number,
    Percent,
    Bytes,
    ByteRate,
    BitRate,
    Milliseconds,
    Celsius,
    Seconds,
    Text,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NetworkUnit {
    #[default]
    Bytes,
    Bits,
}

/// What the page sends to be saved. It never received the widgets' addresses
/// and key names, so it sends blocks without them.
#[derive(Debug, Deserialize)]
pub struct Arrangement {
    pub pages: Vec<ArrangedPage>,
    #[serde(default)]
    pub hidden: Vec<ArrangedBlock>,
}

#[derive(Debug, Deserialize)]
pub struct ArrangedPage {
    id: String,
    name: String,
    groups: Vec<ArrangedGroup>,
}

#[derive(Debug, Deserialize)]
struct ArrangedGroup {
    id: String,
    name: String,
    desktop: Area,
    phone: Area,
    blocks: Vec<ArrangedBlock>,
}

#[derive(Debug, Deserialize)]
pub struct ArrangedBlock {
    id: String,
    name: String,
    desktop: Area,
    phone: Area,
    link: Option<Url>,
    icon: Option<Url>,
    icon_light: Option<Url>,
    figures: Option<Vec<String>>,
}

impl Arrangement {
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        let shown = self
            .pages
            .iter()
            .flat_map(|page| &page.groups)
            .flat_map(|group| &group.blocks);
        shown.chain(&self.hidden).map(|block| block.id.as_str())
    }
}

impl Widget {
    /// The addresses a visitor's browser gets no copy of.
    fn url(&self) -> Option<&Url> {
        match self {
            Widget::Beszel { url, .. }
            | Widget::Arcane { url, .. }
            | Widget::UptimeKuma { url, .. }
            | Widget::Scrutiny { url }
            | Widget::PiHole { url, .. }
            | Widget::Speedtest { url, .. }
            | Widget::Immich { url, .. }
            | Widget::Nextcloud { url, .. }
            | Widget::HomeAssistant { url, .. }
            | Widget::NextDns { url, .. }
            | Widget::Cloudflare { url, .. }
            | Widget::Json { url, .. } => Some(url),
            Widget::Temperature { .. } | Widget::Network { .. } | Widget::Host { .. } => None,
        }
    }
}

impl Desk {
    pub fn empty() -> Self {
        Desk {
            version: VERSION,
            pages: Vec::new(),
            hidden: Vec::new(),
        }
    }

    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.pages
            .iter()
            .flat_map(|page| &page.groups)
            .flat_map(|group| &group.blocks)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut desk: Desk = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if desk.version == 1 {
            desk.version = VERSION;
        }
        desk.check()?;
        Ok(desk)
    }

    /// Changes with the content, so a page can tell whether the desk it shows
    /// is still the saved one.
    pub fn revision(&self) -> String {
        let mut hasher = DefaultHasher::new();
        serde_json::to_string(self)
            .expect("a desk is always JSON")
            .hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }

    /// The new desk: the arrangement, with the widget and the container each
    /// block already had, on a page or hidden. A block with a new id is a
    /// bookmark. No block is ever deleted: one the arrangement leaves out goes
    /// first among the hidden ones.
    pub fn arranged(&self, new: Arrangement) -> Result<Desk, String> {
        let old: HashMap<&str, &Block> = self
            .blocks()
            .chain(&self.hidden)
            .map(|b| (b.id.as_str(), b))
            .collect();
        let block = |new: ArrangedBlock| {
            let old = old.get(new.id.as_str());
            Block {
                container: old.and_then(|old| old.container.clone()),
                widget: old.and_then(|old| old.widget.clone()),
                id: new.id,
                name: new.name,
                desktop: new.desktop,
                phone: new.phone,
                link: new.link,
                icon: new.icon,
                icon_light: new.icon_light,
                figures: new.figures,
            }
        };
        let group = |new: ArrangedGroup| Group {
            id: new.id,
            name: new.name,
            desktop: new.desktop,
            phone: new.phone,
            blocks: new.blocks.into_iter().map(block).collect(),
        };
        let pages = new.pages.into_iter().map(|new| Page {
            id: new.id,
            name: new.name,
            groups: new.groups.into_iter().map(group).collect(),
        });
        let pages: Vec<Page> = pages.collect();
        let mut hidden: Vec<Block> = new.hidden.into_iter().map(block).collect();
        let kept: HashSet<&str> = pages
            .iter()
            .flat_map(|page| &page.groups)
            .flat_map(|group| &group.blocks)
            .chain(&hidden)
            .map(|block| block.id.as_str())
            .collect();
        let left: Vec<Block> = self
            .blocks()
            .chain(&self.hidden)
            .filter(|block| !kept.contains(block.id.as_str()))
            .cloned()
            .collect();
        hidden.splice(0..0, left);
        let desk = Desk {
            version: VERSION,
            pages,
            hidden,
        };
        desk.check()?;
        Ok(desk)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!(
                "it has format {}, this version reads format {VERSION}",
                self.version
            ));
        }
        let mut ids = HashSet::new();
        let mut new_id = |id: &str| {
            let valid = !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !valid {
                return Err(format!(
                    "the id \"{id}\" must have only lowercase letters, digits and hyphens"
                ));
            }
            if !ids.insert(id.to_string()) {
                return Err(format!("the id \"{id}\" is there twice"));
            }
            Ok(())
        };
        for page in &self.pages {
            new_id(&page.id)?;
            for group in &page.groups {
                new_id(&group.id)?;
                fits(&group.id, group.desktop, DESKTOP_COLUMNS)?;
                fits(&group.id, group.phone, PHONE_COLUMNS)?;
                for block in &group.blocks {
                    new_id(&block.id)?;
                    checked(block, group.desktop.w, group.phone.w)?;
                }
            }
        }
        for block in &self.hidden {
            new_id(&block.id)?;
            checked(block, DESKTOP_COLUMNS, PHONE_COLUMNS)?;
        }
        Ok(())
    }
}

/// A block fits the columns it has and has only web addresses.
fn checked(block: &Block, desktop: u32, phone: u32) -> Result<(), String> {
    fits(&block.id, block.desktop, desktop)?;
    fits(&block.id, block.phone, phone)?;
    figures(&block.id, block.figures.as_deref().unwrap_or_default())?;
    let service = block.widget.as_ref().and_then(Widget::url);
    for url in [&block.link, &block.icon, &block.icon_light]
        .into_iter()
        .flatten()
        .chain(service)
    {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(format!(
                "\"{}\" has an address that does not start with http or https",
                block.id
            ));
        }
    }
    Ok(())
}

fn figures(id: &str, labels: &[String]) -> Result<(), String> {
    let unique: HashSet<&String> = labels.iter().collect();
    if labels.len() > MOST_FIGURES
        || unique.len() < labels.len()
        || labels.iter().any(String::is_empty)
    {
        return Err(format!(
            "\"{id}\" lists its figures twice, empty or more than {MOST_FIGURES}"
        ));
    }
    Ok(())
}

fn fits(id: &str, area: Area, columns: u32) -> Result<(), String> {
    let end = area.x.checked_add(area.w);
    if area.w == 0 || area.h == 0 || end.is_none_or(|end| end > columns) {
        return Err(format!(
            "\"{id}\" does not fit in the {columns} columns it is in"
        ));
    }
    Ok(())
}

/// Reads the desk. Without a file there is an empty desk; a file that cannot
/// be understood stops the start and is never overwritten.
pub fn load(path: &Path) -> Result<Desk, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Desk::parse(&text).map_err(|error| {
            format!(
                "{} cannot be used: {error}. Correct the file, or move it away to start from an empty page.",
                path.display()
            )
        }),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Desk::empty()),
        Err(error) => Err(format!(
            "{} cannot be read: {error}. Give the user Lu's Desk runs as permission to read it.",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn desk(block: Value) -> Value {
        json!({"version": 1, "pages": [{"id": "casa", "name": "Casa", "groups": [{
            "id": "rete", "name": "Rete",
            "desktop": {"x": 0, "y": 0, "w": 8, "h": 6},
            "phone": {"x": 0, "y": 0, "w": 4, "h": 6},
            "blocks": [block],
        }]}]})
    }

    fn block(changes: Value) -> Value {
        let mut block = json!({
            "id": "router", "name": "Router", "link": "http://192.168.1.1/",
            "desktop": {"x": 0, "y": 0, "w": 1, "h": 1},
            "phone": {"x": 0, "y": 0, "w": 1, "h": 1},
        });
        for (key, value) in changes.as_object().expect("object") {
            block[key] = value.clone();
        }
        block
    }

    fn problem(value: Value) -> String {
        Desk::parse(&value.to_string()).expect_err("refused")
    }

    #[test]
    fn reads_a_bookmark_and_a_widget() {
        let widget = json!({"type": "network", "interface": "enp2s0"});
        for changes in [json!({}), json!({"widget": widget})] {
            let text = desk(block(changes)).to_string();
            assert_eq!(Desk::parse(&text).expect("valid").blocks().count(), 1);
        }
    }

    #[test]
    fn refuses_what_the_page_could_not_show() {
        let wide = json!({"x": 1, "y": 0, "w": 8, "h": 1});
        let huge = json!({"x": u32::MAX, "y": 0, "w": 1, "h": 1});
        let flat = json!({"x": 0, "y": 0, "w": 1, "h": 0});
        for area in [wide, huge, flat] {
            assert!(problem(desk(block(json!({"desktop": area})))).contains("columns"));
        }
        assert!(problem(desk(block(json!({"id": "rete"})))).contains("twice"));
        assert!(problem(desk(block(json!({"id": "a b"})))).contains("lowercase"));
        let mut other = desk(block(json!({})));
        other["version"] = json!(3);
        assert!(problem(other).contains("format 3"));
        let twice = json!({"figures": ["cpu", "cpu"]});
        assert!(problem(desk(block(twice))).contains("figures"));
    }

    #[test]
    fn reads_a_file_of_format_1_and_keeps_the_chosen_figures() {
        let old = Desk::parse(&desk(block(json!({}))).to_string()).expect("format 1");
        assert_eq!(old.version, VERSION);
        assert!(old.blocks().next().expect("block").figures.is_none());
        let mut chosen = desk(block(json!({"figures": ["disk", "cpu"]})));
        chosen["version"] = json!(VERSION);
        let new = Desk::parse(&chosen.to_string()).expect("format 2");
        let block = new.blocks().next().expect("block");
        assert_eq!(
            block.figures.as_deref(),
            Some(&["disk".to_string(), "cpu".to_string()][..])
        );
    }

    #[test]
    fn refuses_a_link_that_would_run_code() {
        let script = json!({"link": "javascript:alert(1)"});
        assert!(problem(desk(block(script))).contains("http"));
        let file = json!({"widget": {"type": "scrutiny", "url": "file:///etc/passwd"}});
        assert!(problem(desk(block(file))).contains("http"));
    }

    #[test]
    fn an_arrangement_keeps_the_widgets_the_page_never_saw() {
        let widget = json!({"type": "immich", "url": "http://immich:2283/", "key": "IMMICH_KEY"});
        let full = desk(block(json!({"widget": widget, "container": "immich"})));
        let old = Desk::parse(&full.to_string()).expect("valid");
        let mut sent = desk(block(
            json!({"name": "Foto", "container": true, "widget": {"type": "immich"}}),
        ));
        let mut added = block(json!({"id": "nuovo"}));
        added["desktop"]["x"] = json!(1);
        let blocks = &mut sent["pages"][0]["groups"][0]["blocks"];
        blocks.as_array_mut().expect("blocks").push(added);

        let new = serde_json::from_value(sent.clone()).expect("arrangement");
        let new = old.arranged(new).expect("new desk");
        let blocks: Vec<&Block> = new.blocks().collect();
        assert_eq!(blocks[0].name, "Foto");
        assert_eq!(blocks[0].container.as_deref(), Some("immich"));
        assert_eq!(json!(blocks[0].widget), widget);
        assert!(blocks[1].widget.is_none() && blocks[1].container.is_none());
        assert_ne!(old.revision(), new.revision());
        let same = Desk::parse(&full.to_string()).expect("valid");
        assert_eq!(old.revision(), same.revision());

        sent["pages"][0]["groups"][0]["desktop"]["w"] = json!(13);
        let wide = serde_json::from_value(sent).expect("arrangement");
        assert!(old.arranged(wide).expect_err("refused").contains("columns"));
    }

    #[test]
    fn a_missing_file_is_an_empty_desk_and_a_broken_one_is_reported() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("desk.json");
        assert!(load(&path).expect("empty").pages.is_empty());
        std::fs::write(&path, "{").expect("write");
        let error = load(&path).expect_err("broken");
        assert!(error.contains("desk.json") && error.contains("Correct the file"));
    }
}
