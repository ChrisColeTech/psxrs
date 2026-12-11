//! The module store: psxrs's translations and the pipeline keys built from them, kept across
//! runs in the title's cache folder (never a dump). One record file per kind and key
//! (`model/cache_record.rs`) in a folder named by the translator version (`build.rs`); other
//! versions' folders are removed at open, and each record names its version and key again,
//! so no changed translator or input is given an old translation. A record that doesn't check
//! out is refused and counted, and its caller's rebuild replaces it. Records are written under
//! a name of their own, then renamed: a reader never sees half of one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{self, Relaxed};
use std::sync::{Arc, Mutex, PoisonError};

use crate::constants::cache::{
    RECORD_EXTENSION, STAGED_EXTENSION, STORE_NAME_BYTES, STORE_PREFIX, TRANSLATOR_VERSION,
};
use crate::model::cache_record::{RecordName, unwrap, wrap};

type Name = (u32, [u8; 32]);

pub(crate) struct ModuleStore {
    folder: PathBuf,
    version: [u8; 32],
    /// Records read at boot (`preload`), each given once, then read from its file again.
    preloaded: Mutex<HashMap<Name, Vec<u8>>>,
    /// Records given, records not found, records refused, records written.
    counts: [AtomicU64; 4],
    staged: AtomicU64,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl ModuleStore {
    /// The store of this build's translator in `cache` (the title's cache folder).
    pub fn open(cache: &Path) -> Result<Self, String> {
        Self::open_versioned(cache, TRANSLATOR_VERSION)
    }

    pub fn open_versioned(cache: &Path, version: [u8; 32]) -> Result<Self, String> {
        let name = format!("{STORE_PREFIX}{}", hex(&version[..STORE_NAME_BYTES]));
        let folder = cache.join(&name);
        let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
        std::fs::create_dir_all(&folder).map_err(failed)?;
        for entry in std::fs::read_dir(cache).map_err(failed)?.flatten() {
            let other = entry.file_name().to_string_lossy().into_owned();
            let stale = other.starts_with(STORE_PREFIX) && other != name && entry.path().is_dir();
            if stale && let Err(error) = std::fs::remove_dir_all(entry.path()) {
                eprintln!("module store: {other} (another version) not removed: {error}");
            }
        }
        Ok(Self {
            folder,
            version,
            preloaded: Mutex::default(),
            counts: Default::default(),
            staged: AtomicU64::new(0),
        })
    }

    /// The store in the folder of the title's pipeline cache file, when one is named; `None`,
    /// saying why, when it can't be opened (the run then keeps nothing).
    pub fn beside(pipeline_cache: Option<&Path>) -> Option<Arc<Self>> {
        match Self::open(pipeline_cache?.parent()?) {
            Ok(store) => Some(Arc::new(store)),
            Err(error) => {
                eprintln!("module store not used: {error}");
                None
            }
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn path(&self, (kind, key): Name) -> PathBuf {
        let file = format!("{kind}-{}.{RECORD_EXTENSION}", hex(&key));
        self.folder.join(file)
    }

    fn record_name(&self, (kind, key): Name) -> RecordName {
        RecordName {
            kind,
            version: self.version,
            key,
        }
    }

    fn count(&self, which: usize) {
        self.counts[which].fetch_add(1, Ordering::Relaxed);
    }

    /// The payload kept under `kind` and `key`, when a record checks out.
    pub fn fetch(&self, kind: u32, key: [u8; 32]) -> Option<Vec<u8>> {
        let mut preloaded = self
            .preloaded
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let found = preloaded.remove(&(kind, key));
        drop(preloaded);
        if let Some(payload) = found {
            self.count(0);
            return Some(payload);
        }
        let bytes = match std::fs::read(self.path((kind, key))) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.count(1);
                return None;
            }
        };
        match unwrap(&self.record_name((kind, key)), &bytes) {
            Ok(payload) => {
                self.count(0);
                Some(payload.to_vec())
            }
            Err(why) => {
                self.count(2);
                eprintln!(
                    "module store: record {kind}-{} refused: {why}",
                    hex(&key[..8])
                );
                None
            }
        }
    }

    /// Keeps `payload` under `kind` and `key`, in place of any record there.
    pub fn keep(&self, kind: u32, key: [u8; 32], payload: &[u8]) -> Result<(), String> {
        let path = self.path((kind, key));
        let staged = self.staged.fetch_add(1, Ordering::Relaxed);
        let process = std::process::id();
        let staging = path.with_extension(format!("{process}-{staged}.{STAGED_EXTENSION}"));
        let failed = |error: std::io::Error| format!("{}: {error}", path.display());
        let bytes = wrap(&self.record_name((kind, key)), payload);
        std::fs::write(&staging, bytes).map_err(failed)?;
        std::fs::rename(&staging, &path).map_err(failed)?;
        self.count(3);
        Ok(())
    }

    /// Whether a record of `kind` and `key` is there, unchecked.
    pub fn holds(&self, kind: u32, key: [u8; 32]) -> bool {
        self.path((kind, key)).is_file()
    }

    /// What the store has given and kept, for the run's log. Refused records are named only
    /// when there were some: the harness reads the word as a fault of the run
    /// (`scripts/play_progress.py`), which a store that refused nothing is not.
    pub fn line(&self) -> String {
        let [given, missed, refused, kept] = self.counts.each_ref().map(|it| it.load(Relaxed));
        let refused = match refused {
            0 => String::new(),
            count => format!(", {count} refused"),
        };
        format!(
            "module store {}: {given} records given, {missed} not found{refused}, {kept} kept",
            self.folder.display()
        )
    }
}

#[path = "module_store_records.rs"]
mod records;
#[cfg(test)]
#[path = "tests/module_store.rs"]
mod tests;
