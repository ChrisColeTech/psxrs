//! Why batches of recorded draws ended: how many for each reason, and how many draws they
//! had, since they were last taken. For a developer's progress line. Only a batch that had
//! something recorded counts: a fence with nothing before it ends none. **These say how often
//! draws had to be finished, not when guest memory must be read again**
//! (`docs/waves/BATCH.md`).

use std::sync::atomic::{AtomicU64, Ordering};

/// Why the draws so far must be finished.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Flush {
    /// An end-of-pipe packet says that they are done.
    EndOfPipe,
    /// So does an end-of-shader packet.
    EndOfShader,
    /// The stream waits, perhaps for the CPU.
    Wait,
    /// The end of a draw command buffer, or a stop in it.
    BufferEnd,
    /// The batch reached one of its limits.
    Full,
    /// A target of another shape takes the place of one that a draw may use.
    TargetReplaced,
    /// A target is shown or read back.
    TargetShown,
    /// A draw that must be alone, and what was recorded before it (PS5 draws).
    Alone,
    /// A target is filled with a fast clear's colour (`gfx10/dcc_fill.rs`).
    TargetCleared,
    /// A kept bindless table that recorded draws use changes (`platform/render/tables.rs`).
    TableChanged,
    /// Draws that read guest memory when they run (`Bound::Guest`) come before a write of it
    /// by a dispatch or a packet.
    LiveRead,
    /// The wave-model dispatches put off are submitted and waited for (`wave_batch.rs`): only
    /// their times are kept, in `batch_times.rs`; they end no batch of draws.
    WaveDispatches,
}

pub(crate) const NAMES: [&str; 12] = [
    "end of pipe",
    "end of shader",
    "wait",
    "buffer end",
    "full",
    "target replaced",
    "target shown",
    "alone",
    "target cleared",
    "table changed",
    "live read",
    "wave dispatches",
];

/// Each reason's batches and their draws.
struct Totals([(AtomicU64, AtomicU64); NAMES.len()]);

impl Totals {
    const fn new() -> Self {
        Self([const { (AtomicU64::new(0), AtomicU64::new(0)) }; NAMES.len()])
    }

    fn add(&self, flush: Flush, draws: usize) {
        let (batches, held) = &self.0[flush as usize];
        batches.fetch_add(1, Ordering::Relaxed);
        held.fetch_add(draws as u64, Ordering::Relaxed);
    }

    fn take(&self) -> Vec<(&'static str, u64, u64)> {
        let take = |count: &AtomicU64| count.swap(0, Ordering::Relaxed);
        let each = NAMES.iter().zip(&self.0);
        each.map(|(name, (batches, draws))| (*name, take(batches), take(draws)))
            .collect()
    }
}

static TOTALS: Totals = Totals::new();

/// Counts a batch of this many draws, which ended for this reason.
pub(crate) fn add(flush: Flush, draws: usize) {
    TOTALS.add(flush, draws);
}

/// Each reason's name, how many batches ended for it and how many draws they had, since the
/// last call.
pub fn take_flushes() -> Vec<(&'static str, u64, u64)> {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/flushes.rs"]
mod tests;
