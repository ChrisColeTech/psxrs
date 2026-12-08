//! `PSXRS_LIFT_SAMPLE=<guest thread ids>`: where chosen guest threads spend their time, including
//! the lifted code that `PSXRS_LIFT_WHERE` can't see (it reports a thread only from inside an
//! import). One host thread suspends each chosen thread about every millisecond, reads its RIP
//! and resumes it; the RIP is placed by the image's symbol table (`symbols.rs`), and a thread the
//! host is answering an import for counts as HLE (`marks.rs`). Every 10 s, and for the whole run
//! at its end, a `lift sample` line per thread gives its samples by kind and its top places.
//! The image isn't changed: the runner's code and its symbols are read as they are.

#[cfg(windows)]
pub(crate) mod exports;
#[cfg(windows)]
pub(crate) mod identify;
pub(crate) mod marks;
#[cfg(windows)]
pub(crate) mod modules;
#[cfg(windows)]
pub(crate) mod symbols;
#[cfg(windows)]
pub(crate) mod tally;

#[cfg(windows)]
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Child;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

#[cfg(windows)]
use symbols::Symbols;

use crate::constants::sample as words;

/// The guest thread ids that `PSXRS_LIFT_SAMPLE` names; `None` when it isn't set.
pub(crate) fn wanted() -> Option<Result<Vec<u64>, String>> {
    let value = std::env::var(words::ENV).ok()?;
    Some(parse(&value))
}

pub(crate) fn parse(value: &str) -> Result<Vec<u64>, String> {
    let ids: Result<Vec<u64>, _> = value
        .split(',')
        .map(|id| id.trim().parse::<u64>())
        .collect();
    match ids {
        Ok(ids) if !ids.is_empty() && ids.iter().all(|&id| id > 0 && id < words::GUEST_THREADS) => {
            Ok(ids)
        }
        _ => Err(format!(
            "{}={value}: give guest thread ids from 1 to {}, comma-separated",
            words::ENV,
            words::GUEST_THREADS - 1
        )),
    }
}

/// Reads the functions of `image` from its symbol table.
#[cfg(windows)]
pub(crate) fn read_symbols(image: &Path) -> Result<Symbols, String> {
    let failed = |error: std::io::Error| format!("{}: {error}", image.display());
    let mut file = std::fs::File::open(image).map_err(failed)?;
    let mut headers = vec![0; 4096];
    file.read_exact(&mut headers).map_err(failed)?;
    let layout = symbols::layout(&headers)?;
    file.seek(SeekFrom::Start(layout.table_at))
        .map_err(failed)?;
    let mut table = Vec::new();
    file.read_to_end(&mut table).map_err(failed)?;
    Symbols::read(&layout, &table)
}

/// The running sampler; stopping it prints the whole run's lines.
pub(crate) struct Sampler {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Sampler {
    pub(crate) fn finish(mut self) {
        self.end();
    }

    fn end(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.end();
    }
}

/// Starts sampling the guest in `child` when the switch is set. `imports` names the host's
/// import indexes.
#[cfg(windows)]
pub(crate) fn start(
    child: &Child,
    root: &Path,
    imports: Vec<String>,
) -> Result<Option<Sampler>, String> {
    let Some(wanted) = wanted() else {
        return Ok(None);
    };
    let wanted = wanted?;
    let symbols = read_symbols(&root.join("lift-image.exe"))?;
    let memory = crate::services::platform::ProcessMemory::open(child)?;
    let guest = run::Guest {
        pid: child.id(),
        memory,
        wanted,
    };
    marks::enable();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let thread = std::thread::Builder::new()
        .name("lift-sample".to_owned())
        .spawn(move || run::sample(guest, symbols, imports, flag))
        .map_err(|error| error.to_string())?;
    Ok(Some(Sampler {
        stop,
        thread: Some(thread),
    }))
}

#[cfg(not(windows))]
pub(crate) fn start(
    _child: &Child,
    _root: &Path,
    _imports: Vec<String>,
) -> Result<Option<Sampler>, String> {
    match wanted() {
        None => Ok(None),
        Some(_) => Err(format!("{} is implemented for Windows only", words::ENV)),
    }
}

#[cfg(windows)]
pub(crate) mod run;

#[cfg(test)]
#[cfg(windows)]
#[path = "../tests/sampler.rs"]
mod tests;
