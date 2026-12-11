//! The store's records read whole (`module_store.rs`): every one of a kind, at boot.

use std::collections::HashMap;
use std::sync::PoisonError;

use super::ModuleStore;
use crate::constants::cache::RECORD_EXTENSION;
use crate::model::cache_record::{name_of, unwrap};

impl ModuleStore {
    /// Every record of `kind` that checks out, as key and payload. A refused one is counted.
    pub fn records(&self, kind: u32) -> Vec<([u8; 32], Vec<u8>)> {
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let (prefix, extension) = (format!("{kind}-"), format!(".{RECORD_EXTENSION}"));
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if !file.starts_with(&prefix) || !file.ends_with(&extension) {
                continue;
            }
            let Ok(bytes) = std::fs::read(entry.path()) else {
                continue;
            };
            let checked = name_of(&bytes).and_then(|name| {
                let wanted = self.record_name((kind, name.key));
                unwrap(&wanted, &bytes).map(|payload| (name.key, payload.to_vec()))
            });
            match checked {
                Ok(record) => found.push(record),
                Err(why) => {
                    self.count(2);
                    eprintln!("module store: {file} refused: {why}");
                }
            }
        }
        found
    }

    /// Reads every record of `kinds` in, to be given once each without touching the disk.
    pub fn preload(&self, kinds: &[u32]) -> usize {
        let mut read = HashMap::new();
        for &kind in kinds {
            read.extend((self.records(kind).into_iter()).map(|(key, it)| ((kind, key), it)));
        }
        let count = read.len();
        let mut preloaded = self.preloaded.lock();
        let preloaded = preloaded.as_mut().unwrap_or_else(PoisonError::get_mut);
        for (name, payload) in read {
            preloaded.entry(name).or_insert(payload);
        }
        count
    }
}
