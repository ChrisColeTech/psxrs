//! A test run's one folder: everything the run writes goes in it, and it is never a place that
//! another run uses. It must be new, empty, or an earlier test run's (it holds the marker file),
//! and the marker is locked while a run uses it. Paths are compared as the files they lead to,
//! through links and junctions, without regard to case.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::constants::{test_run as words, window};

pub struct TestRun {
    folder: PathBuf,
    silent: bool,
    used: AtomicU64,
    /// Locked until the run ends.
    _marker: File,
}

/// Where other runs write or read.
#[derive(Clone, Copy, Default)]
pub struct Shared<'a> {
    /// The run's folder may be inside these, but may not be or hold one.
    pub beside: &'a [PathBuf],
    /// The run's folder may not be, hold, or be inside these.
    pub apart: &'a [PathBuf],
}

impl TestRun {
    /// Takes `folder` for one run, or says why not. Nothing is written before every check of
    /// the folder itself has passed.
    pub fn open(folder: &Path, silent: bool, shared: Shared<'_>) -> Result<Self, String> {
        let refuse = |reason: &str| format!("{}: {}: {reason}", words::REFUSED, folder.display());
        if !folder.is_absolute() {
            return Err(refuse(words::NOT_ABSOLUTE));
        }
        let own = real(folder)?;
        for (places, may_be_inside) in [(shared.beside, true), (shared.apart, false)] {
            for place in places {
                let other = real(place)?;
                let named = |reason| refuse(&format!("{reason}: {}", place.display()));
                if other.starts_with(&own) {
                    return Err(named(words::SHARED));
                }
                if !may_be_inside && own.starts_with(&other) {
                    return Err(named(words::INSIDE_SHARED));
                }
            }
        }
        let marker = folder.join(words::MARKER);
        let empty = match std::fs::read_dir(folder) {
            Ok(mut entries) => entries.next().is_none(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
            Err(error) => return Err(refuse(&error.to_string())),
        };
        if !empty && !marker.is_file() {
            return Err(refuse(words::NOT_ITS_OWN));
        }
        std::fs::create_dir_all(folder).map_err(|error| refuse(&error.to_string()))?;
        if empty {
            std::fs::write(&marker, words::MARKER_TEXT)
                .map_err(|error| refuse(&error.to_string()))?;
        }
        let file = File::options()
            .read(true)
            .open(&marker)
            .map_err(|error| refuse(&error.to_string()))?;
        lock(&file, folder)?;
        let run = Self {
            folder: folder.to_path_buf(),
            silent,
            used: AtomicU64::new(0),
            _marker: file,
        };
        for (_, place) in run.places() {
            run.check(&place)?;
        }
        Ok(run)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The window's settings, loaded and saved.
    pub fn settings(&self) -> PathBuf {
        self.folder.join(window::CONFIG_FILE)
    }

    pub fn silent(&self) -> bool {
        self.silent
    }

    /// Notes that somebody used the window: how often that has happened.
    pub fn note_use(&self) -> u64 {
        self.used.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Refuses a `path` that leads outside the run's folder.
    pub fn check(&self, path: &Path) -> Result<(), String> {
        if real(path)?.starts_with(real(&self.folder)?) {
            return Ok(());
        }
        Err(format!("{}: {}", path.display(), words::OUTSIDE))
    }

    /// What the run writes, and where.
    pub fn places(&self) -> Vec<(&'static str, PathBuf)> {
        let [data, temp] = words::STORAGE;
        [
            ("settings", window::CONFIG_FILE),
            ("log", window::LOG_FILE),
            ("run log", words::RUN_LOG),
            ("captures", words::CAPTURES),
            ("saves", words::SAVES),
            ("data", data),
            ("temp", temp),
            ("metrics", ""),
        ]
        .map(|(what, name)| (what, self.folder.join(name)))
        .to_vec()
    }

    /// The log's lines about the run: that it is one, its rules, and each place.
    pub fn lines(&self) -> Vec<String> {
        let audio = match self.silent {
            true => words::AUDIO_SILENT,
            false => words::AUDIO_ON,
        };
        let mut lines = vec![format!("test run: on, in {}", self.folder.display())];
        lines.extend([words::INPUT, words::WINDOW, audio].map(str::to_owned));
        let places = self.places();
        let places = places.iter();
        lines.extend(places.map(|(what, at)| format!("test run: {what}: {}", at.display())));
        lines
    }

    /// The lines a test run adds to the pipe's `status`.
    pub fn status(&self, window: isize) -> String {
        format!(
            "test_run {}\ntest_run_used {}\ntest_run_audio {}\ntest_run_window {window}\n",
            self.folder.display(),
            self.used.load(Ordering::Acquire),
            if self.silent { "silent" } else { "on" },
        )
    }
}

/// Locks the marker, or says the folder is in use. `flock` locks are inherited by a forked
/// child of another run until it execs, so a refusal can be transient; after `LOCK_TRIES`
/// waits of `LOCK_WAIT_MS` it names the folder.
fn lock(file: &File, folder: &Path) -> Result<(), String> {
    let refuse = |reason: &str| format!("{}: {}: {reason}", words::REFUSED, folder.display());
    let mut tries = 0;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::WouldBlock) if tries < words::LOCK_TRIES => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(words::LOCK_WAIT_MS));
            }
            Err(TryLockError::WouldBlock) => return Err(refuse(words::IN_USE)),
            Err(TryLockError::Error(error)) => return Err(refuse(&error.to_string())),
        }
    }
}

/// Where `path` leads, in lower case: its existing part followed through links, and the rest
/// as written.
fn real(path: &Path) -> Result<PathBuf, String> {
    let failed = |reason: String| format!("{}: {}: {reason}", words::REFUSED, path.display());
    let absolute = std::path::absolute(path).map_err(|error| failed(error.to_string()))?;
    let mut existing = absolute.as_path();
    let mut missing = Vec::new();
    let mut found = loop {
        match existing.canonicalize() {
            Ok(found) => break found,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if existing.symlink_metadata().is_ok() {
                    return Err(failed(words::BROKEN_LINK.to_owned()));
                }
                let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
                    return Err(failed(error.to_string()));
                };
                missing.push(name);
                existing = parent;
            }
            Err(error) => return Err(failed(error.to_string())),
        }
    };
    found.extend(missing.into_iter().rev());
    Ok(PathBuf::from(found.to_string_lossy().to_lowercase()))
}
