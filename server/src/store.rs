//! Writes `desk.json` and keeps the versions before it.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::desk::Desk;

/// About twenty evenings of changes; each is a few tens of kilobytes.
const KEPT: usize = 20;

pub struct Store {
    folder: PathBuf,
}

impl Store {
    pub fn new(folder: PathBuf) -> Self {
        Store { folder }
    }

    pub fn file(&self) -> PathBuf {
        self.folder.join("desk.json")
    }

    fn version(&self, time: u64) -> PathBuf {
        self.folder.join("versions").join(format!("{time}.json"))
    }

    /// Keeps the old file among the versions, then puts the new one in its
    /// place in a single step, so a power cut leaves one of the two.
    pub fn write(&self, desk: &Desk) -> Result<(), String> {
        self.replace(desk).map_err(|error| {
            format!(
                "{}: {error}. Give the user Lu's Desk runs as permission to write there.",
                self.folder.display()
            )
        })
    }

    fn replace(&self, desk: &Desk) -> io::Result<()> {
        let text = serde_json::to_string_pretty(desk)?;
        let new = self.folder.join("desk.json.new");
        write_through(&new, &text)?;
        match fs::read(self.file()) {
            Ok(old) => {
                fs::create_dir_all(self.folder.join("versions"))?;
                // After the latest one, also when the clock went back: the
                // oldest are removed.
                let latest = self.versions()?.first().copied().unwrap_or(0);
                let time = milliseconds().max(latest + 1);
                write_through(&self.version(time), &old)?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        fs::rename(&new, self.file())?;
        // The desk is saved: an old version that stays does not change that.
        for old in self.versions().unwrap_or_default().iter().skip(KEPT) {
            if let Err(error) = fs::remove_file(self.version(*old)) {
                tracing::warn!(%error, version = old, "[developer] An old version was not removed");
            }
        }
        Ok(())
    }

    /// When each version was replaced, in milliseconds since 1970, the latest
    /// first.
    pub fn versions(&self) -> io::Result<Vec<u64>> {
        let entries = match fs::read_dir(self.folder.join("versions")) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut times = Vec::new();
        for entry in entries {
            let name = entry?.file_name();
            let time = name.to_str().and_then(|name| name.strip_suffix(".json"));
            times.extend(time.and_then(|time| time.parse::<u64>().ok()));
        }
        times.sort_unstable_by(|a, b| b.cmp(a));
        Ok(times)
    }

    pub fn read_version(&self, time: u64) -> Result<Desk, String> {
        let text = fs::read_to_string(self.version(time)).map_err(|error| error.to_string())?;
        Desk::parse(&text)
    }
}

fn write_through(path: &Path, text: impl AsRef<[u8]>) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(text.as_ref())?;
    file.sync_all()
}

fn milliseconds() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |time| time.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn desk(name: &str) -> Desk {
        let text = json!({"version": 1, "pages": [{"id": "p", "name": name, "groups": []}]});
        Desk::parse(&text.to_string()).expect("desk")
    }

    #[test]
    fn keeps_the_last_twenty_versions() {
        let folder = tempfile::tempdir().expect("folder");
        let store = Store::new(folder.path().into());
        assert!(store.versions().expect("none").is_empty());
        for number in 0..23 {
            store.write(&desk(&number.to_string())).expect("written");
        }
        let current = fs::read_to_string(store.file()).expect("file");
        assert_eq!(Desk::parse(&current).expect("desk").pages[0].name, "22");
        let versions = store.versions().expect("versions");
        assert_eq!(versions.len(), 20);
        let name = |time| {
            store.read_version(time).expect("version").pages[0]
                .name
                .clone()
        };
        assert_eq!(name(versions[0]), "21");
        assert_eq!(name(versions[19]), "2");
        assert!(store.read_version(1).is_err());
    }

    #[test]
    fn a_clock_that_went_back_does_not_lose_the_last_version() {
        let folder = tempfile::tempdir().expect("folder");
        let store = Store::new(folder.path().into());
        store.write(&desk("first")).expect("written");
        let later = milliseconds() + 1_000_000;
        fs::create_dir(folder.path().join("versions")).expect("folder");
        for time in later..later + 20 {
            fs::write(store.version(time), "{}").expect("version");
        }
        store.write(&desk("second")).expect("written");
        let latest = store.versions().expect("versions")[0];
        let kept = store.read_version(latest).expect("version");
        assert_eq!(kept.pages[0].name, "first");
    }

    #[test]
    fn an_old_version_that_cannot_be_removed_does_not_stop_a_save() {
        let folder = tempfile::tempdir().expect("folder");
        let store = Store::new(folder.path().into());
        // A folder cannot be removed as a file.
        fs::create_dir_all(store.version(1)).expect("folder");
        for number in 0..23 {
            store.write(&desk(&number.to_string())).expect("written");
        }
        assert_eq!(store.versions().expect("versions").len(), 21);
    }

    #[test]
    fn a_folder_that_cannot_be_written_says_what_to_do() {
        let store = Store::new("/proc/nothing".into());
        let error = store.write(&desk("a")).expect_err("refused");
        assert!(error.contains("/proc/nothing") && error.contains("permission"));
    }
}
