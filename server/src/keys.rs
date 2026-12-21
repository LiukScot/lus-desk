//! The keys written in the page, in `keys.json` beside `desk.json`. Only the
//! owner of the file can read it, and no answer of the server contains them.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::RwLock;

#[derive(Default)]
pub struct Keys {
    /// None in the tests: nothing is written.
    file: Option<PathBuf>,
    keys: RwLock<HashMap<String, String>>,
}

impl Keys {
    /// A missing file holds no keys; one that cannot be read stops the start,
    /// since widgets would then fail without saying why.
    pub fn load(file: PathBuf) -> Result<Self, String> {
        let keys = match fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|error| format!("{}: {error}", file.display()))?,
            Err(error) if error.kind() == ErrorKind::NotFound => HashMap::new(),
            Err(error) => return Err(format!("{}: {error}", file.display())),
        };
        Ok(Keys {
            file: Some(file),
            keys: RwLock::new(keys),
        })
    }

    pub fn get(&self, name: &str) -> Option<String> {
        self.keys.read().expect("keys").get(name).cloned()
    }

    /// Adds `new` and writes the file in one step, readable by its owner only.
    pub fn add(&self, new: HashMap<String, String>) -> Result<(), String> {
        let mut keys = self.keys.write().expect("keys");
        let mut next = keys.clone();
        next.extend(new);
        if let Some(file) = &self.file {
            let text = serde_json::to_string_pretty(&next).expect("keys are JSON");
            let temporary = file.with_extension("json.new");
            let written = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&temporary)
                .and_then(|mut out| {
                    out.write_all(text.as_bytes())?;
                    out.sync_all()
                })
                .and_then(|()| fs::rename(&temporary, file));
            written.map_err(|error| {
                format!(
                    "{}: {error}. Give the user Lu's Desk runs as permission to write there.",
                    file.display()
                )
            })?;
        }
        *keys = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn keeps_the_keys_for_the_next_start_readable_by_the_owner_only() {
        let folder = tempfile::tempdir().expect("folder");
        let file = folder.path().join("keys.json");
        let keys = Keys::load(file.clone()).expect("no file yet");
        assert_eq!(keys.get("immich-key"), None);
        keys.add(HashMap::from([("immich-key".into(), "secret".into())]))
            .expect("written");
        keys.add(HashMap::from([("pi-hole-password".into(), "other".into())]))
            .expect("written");
        let again = Keys::load(file.clone()).expect("read");
        assert_eq!(again.get("immich-key").as_deref(), Some("secret"));
        assert_eq!(again.get("pi-hole-password").as_deref(), Some("other"));
        let mode = fs::metadata(&file).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let left: Vec<_> = fs::read_dir(folder.path()).expect("folder").collect();
        assert_eq!(left.len(), 1, "no temporary file stays");
    }

    #[test]
    fn a_broken_file_stops_the_start_and_names_it() {
        let folder = tempfile::tempdir().expect("folder");
        let file = folder.path().join("keys.json");
        fs::write(&file, "{").expect("written");
        let error = Keys::load(file).err().expect("refused");
        assert!(error.contains("keys.json"));
    }

    #[test]
    fn a_folder_that_cannot_be_written_keeps_the_keys_as_they_were() {
        let keys = Keys {
            file: Some("/proc/nothing/keys.json".into()),
            ..Keys::default()
        };
        let error = keys
            .add(HashMap::from([("a".into(), "b".into())]))
            .expect_err("refused");
        assert!(error.contains("permission"));
        assert_eq!(keys.get("a"), None);
    }
}
