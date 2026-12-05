//! What the queue has done so far. Each thing is counted after it has happened, so a draw, a
//! flip or a label that stopped its buffer isn't counted. With `PSXRS_GFX10_COUNTS` set, they
//! are printed about once a second, and whenever a buffer stops.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::constants::GFX10_COUNTS_ENV;
use crate::model::gfx10::Command;

const INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub(super) struct Counts {
    submits: AtomicU64,
    finished: AtomicU64,
    draws: AtomicU64,
    flips: AtomicU64,
    labels: AtomicU64,
    htile_tests: AtomicU64,
    dispatches: AtomicU64,
    printed: Mutex<Option<Instant>>,
}

/// The counts at one moment.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Gfx10Counts {
    /// Buffers given to the queue, and those that ran to their end.
    pub submits: u64,
    pub finished: u64,
    pub draws: u64,
    pub flips: u64,
    /// Releases that wrote a value. Other writes to memory aren't labels.
    pub labels: u64,
    /// Draws that tested depth on a surface with HTILE, against the host's image. If a picture
    /// with any of them is wrong, look at `renderer/gfx10/htile.rs` first.
    pub htile_tests: u64,
    /// Dispatches that ran, or that compiled and passed their check and store nothing.
    pub dispatches: u64,
}

impl Counts {
    pub fn now(&self) -> Gfx10Counts {
        let count = |value: &AtomicU64| value.load(Ordering::Relaxed);
        Gfx10Counts {
            submits: count(&self.submits),
            finished: count(&self.finished),
            draws: count(&self.draws),
            flips: count(&self.flips),
            labels: count(&self.labels),
            htile_tests: count(&self.htile_tests),
            dispatches: count(&self.dispatches),
        }
    }

    pub fn tested_with_htile(&self) {
        self.htile_tests.fetch_add(1, Ordering::Relaxed);
    }

    /// Counts a command that has been done.
    pub fn done(&self, command: &Command<'_>) {
        let count = match command {
            Command::Draw { .. } | Command::DrawListed { .. } | Command::DrawIndirect { .. } => {
                &self.draws
            }
            Command::Flip { .. } => &self.flips,
            Command::Dispatch { .. } | Command::DispatchIndirect { .. } => &self.dispatches,
            Command::Release { bytes, .. } if *bytes != 0 => &self.labels,
            _ => return,
        };
        count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn submitted(&self) {
        self.submits.fetch_add(1, Ordering::Relaxed);
    }

    /// Counts the end of a buffer, if it ran to it, and prints the counts when it is time.
    pub fn ended(&self, finished: bool) {
        self.finished
            .fetch_add(u64::from(finished), Ordering::Relaxed);
        if std::env::var_os(GFX10_COUNTS_ENV).is_none() {
            return;
        }
        let Ok(mut printed) = self.printed.lock() else {
            return;
        };
        if !finished || printed.is_none_or(|last| last.elapsed() >= INTERVAL) {
            *printed = Some(Instant::now());
            eprintln!("gfx10 counts: {:?}", self.now());
        }
    }
}
