//! Writes `desk.json` and keeps the one before it.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::desk::Desk;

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

    /// The keys written in the page.
    pub fn keys(&self) -> PathBuf {
        self.folder.join("keys.json")
    }

    /// The desk before the last save, to put back by hand after a mistake.
    pub fn previous(&self) -> PathBuf {
        self.folder.join("desk.previous.json")
    }

    /// Keeps the old file as the previous one, then puts the new one in its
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
                let previous = self.folder.join("desk.previous.json.new");
                write_through(&previous, &old)?;
                fs::rename(&previous, self.previous())?;
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        fs::rename(&new, self.file())
    }
}

fn write_through(path: &Path, text: impl AsRef<[u8]>) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(text.as_ref())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn desk(name: &str) -> Desk {
        let text = json!({"version": 2, "pages": [{"id": "p", "name": name, "groups": []}]});
        Desk::parse(&text.to_string()).expect("desk")
    }

    fn name(path: PathBuf) -> String {
        let text = fs::read_to_string(path).expect("file");
        Desk::parse(&text).expect("desk").pages[0].name.clone()
    }

    #[test]
    fn keeps_the_desk_before_the_last_save() {
        let folder = tempfile::tempdir().expect("folder");
        let store = Store::new(folder.path().into());
        store.write(&desk("first")).expect("written");
        assert!(!store.previous().exists());
        for next in ["second", "third"] {
            store.write(&desk(next)).expect("written");
        }
        assert_eq!(name(store.file()), "third");
        assert_eq!(name(store.previous()), "second");
        let left: Vec<_> = fs::read_dir(folder.path()).expect("folder").collect();
        assert_eq!(left.len(), 2, "no temporary file stays");
    }

    #[test]
    fn a_folder_that_cannot_be_written_says_what_to_do() {
        let store = Store::new("/proc/nothing".into());
        let error = store.write(&desk("a")).expect_err("refused");
        assert!(error.contains("/proc/nothing") && error.contains("permission"));
    }
}
