//! Optional lane evidence, aggregated per bank and printed only with its shutdown stats.
//! `PSXRS_DIAG_LANE_PROOF` selects comma-separated hexadecimal guest program hashes.
//! `run_lane` and a runner-local miss's `WaveBank::take` are synchronous on this thread.
//! Worker builds and other threads cannot contribute to the active dispatch.

use std::cell::RefCell;
use std::fmt::{self, Write};
use std::marker::PhantomData;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use shader::{DispatchModule, ImageShape};

use crate::services::platform::LaneDispatch;

const SWITCH: &str = "PSXRS_DIAG_LANE_PROOF";
const HASHES: usize = 16;
const ROWS: usize = 32;
const IMAGES: usize = 4;

#[derive(Default)]
struct Slot {
    rows: Mutex<Vec<(Row, u64)>>,
    dropped: AtomicU64,
}

pub(crate) struct Proof(Vec<(u64, Slot)>);

impl Proof {
    pub(crate) fn configured() -> Self {
        Self::parse(&std::env::var(SWITCH).unwrap_or_default()).unwrap_or_else(|| Self(Vec::new()))
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        if value == "0" || value.len() > HASHES * 20 {
            return None;
        }
        let mut slots = Vec::new();
        for part in value.split(',') {
            let hex = part.trim();
            let hex = hex.strip_prefix("0x").unwrap_or(hex);
            if hex.len() > 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let hash = u64::from_str_radix(hex, 16).ok()?;
            if slots.iter().any(|&(h, _)| h == hash) || slots.len() == HASHES {
                return None;
            }
            slots.push((hash, Slot::default()));
        }
        Some(Self(slots))
    }

    pub(crate) fn begin(&self, hash: u64) -> Option<Scope<'_>> {
        let (_, slot) = self.0.iter().find(|(h, _)| *h == hash)?;
        let previous = ACTIVE.replace(Some(Row::default()));
        Some(Scope(slot, previous.map(Box::new), PhantomData))
    }

    pub(crate) fn summary(&self) -> String {
        let mut out = String::new();
        for (hash, slot) in &self.0 {
            let dropped = slot.dropped.load(Ordering::Relaxed);
            let _ = write!(out, "\nlane-proof hash={hash:016x} dropped={dropped}");
            let Ok(rows) = slot.rows.try_lock() else {
                out.push_str(" unavailable");
                continue;
            };
            let _ = write!(out, " rows={}", rows.len());
            for (row, count) in rows.iter() {
                let _ = write!(out, "\nlane-proof hash={hash:016x} count={count} {row:?}");
            }
        }
        out
    }
}

#[derive(Debug, Default, PartialEq)]
enum Outcome {
    #[default]
    Error,
    Refused,
    Recorded,
}

#[derive(Debug, Default, PartialEq)]
struct Row {
    outcome: Outcome,
    // None = no discovery, empty = known to have no direct T#.
    direct: Option<Vec<(usize, Option<u32>)>>,
    variant: Option<u64>,
    compiled: Vec<(u32, ImageShape, Option<u32>)>,
    truncated: bool,
    keys: Vec<u64>,
    takes: Vec<(&'static str, Digest)>,
    local: usize,
}

thread_local! {
    static ACTIVE: RefCell<Option<Row>> = const { RefCell::new(None) };
}

#[derive(PartialEq)]
struct Digest([u8; 32]);

impl fmt::Debug for Digest {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(out, "{byte:02x}")?;
        }
        Ok(())
    }
}

// A scope must end on the recording thread.
pub(crate) struct Scope<'a>(&'a Slot, Option<Box<Row>>, PhantomData<*const ()>);

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        let Some(row) = ACTIVE.replace(self.1.take().map(|r| *r)) else {
            return;
        };
        if let Ok(mut rows) = self.0.rows.try_lock() {
            if let Some((_, n)) = rows.iter_mut().find(|(r, _)| r == &row) {
                *n = n.saturating_add(1);
                return;
            }
            if rows.len() < ROWS {
                rows.push((row, 1));
                return;
            }
        }
        self.0.dropped.fetch_add(1, Ordering::Relaxed);
    }
}

fn update(change: impl FnOnce(&mut Row)) {
    ACTIVE.with_borrow_mut(|active| {
        if let Some(row) = active {
            change(row);
        }
    });
}

/// A planning or Again pass is not a terminal outcome. Never carry its variant forward.
pub(crate) fn lookup(paths: Option<&[(usize, usize)]>, user: &[u32]) {
    update(|row| {
        *row = Row::default();
        row.direct = paths.map(|paths| {
            row.truncated = paths.len() > IMAGES;
            let read = |&(a, b)| (a, user.get(a..b).map(|w: &[u32]| w[3] >> 28));
            paths.iter().take(IMAGES).map(read).collect()
        });
    });
}

pub(crate) fn selected(module: &DispatchModule, key: u64) {
    update(|row| {
        row.variant = Some(key);
        let images = &module.resources().images;
        row.truncated |= images.len() > IMAGES;
        for image in images.iter().take(IMAGES) {
            let kind = image.descriptor.map(|words| words[3] >> 28);
            row.compiled.push((image.binding, image.shape, kind));
        }
    });
}

pub(crate) fn pipelines(lanes: &[LaneDispatch<'_>]) {
    update(|row| row.keys.extend(lanes.iter().map(|lane| lane.key)));
}

/// Only successful acquisitions. A cut may acquire zero, one or both halves.
pub(crate) fn taken(digest: &[u8; 32], built: bool) {
    update(|row| {
        let source = if built { "built" } else { "preloaded" };
        if row.takes.len() < row.keys.len() {
            row.takes.push((source, Digest(*digest)));
        } else {
            row.truncated = true;
        }
    });
}

pub(crate) fn refused() {
    update(|row| row.outcome = Outcome::Refused);
}

/// Only a successful recording proves that every key without a take was a local hit.
pub(crate) fn recorded() {
    update(|row| {
        row.outcome = Outcome::Recorded;
        row.local = row.keys.len().saturating_sub(row.takes.len());
    });
}

#[cfg(test)]
#[path = "tests/compute_lane_trace.rs"]
mod tests;
