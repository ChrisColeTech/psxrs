//! Where a PS5 title's buffers spend their time, since they were last taken: for a developer's
//! progress line. Only counting: nothing here decides what is drawn or when.
//!
//! **Parts nest:** a buffer holds its draws, waits, safe-buffer waits and flips; a draw holds
//! the building of its request and the device's work; building holds the lookups of kept
//! modules, the compiles and the reads of program code. Each part's time includes the parts inside it. A draw also includes its wait
//! for the renderer's lock, and the device's work includes the renderer's own phases.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::model::gfx10::Command;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Part {
    /// A whole buffer, from `AgcQueue::submit`'s start to its end.
    Buffers,
    /// A draw packet, to its end on the device.
    Draws,
    /// Putting a draw's request together from its registers and guest memory.
    Building,
    /// Translating one program for the device.
    Compiles,
    /// Reading one program's code from guest memory, up to its footer.
    CodeReads,
    /// The device's side of a draw: targets, textures, pipeline, recording, submit and wait.
    Device,
    /// A wait on guest memory (`WAIT_REG_MEM`).
    Waits,
    /// A wait until a display buffer has no flip queued.
    SafeWaits,
    /// A flip packet.
    Flips,
    /// Looking a program's compile input up among the kept modules. One that isn't found is
    /// compiled next.
    Lookups,
}

const PARTS: usize = 10;

/// How many of one part there were, and their time.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Spent {
    pub count: u64,
    pub time: Duration,
}

/// Each part, in the order of `Part`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Gfx10Times {
    pub buffers: Spent,
    pub draws: Spent,
    pub building: Spent,
    pub compiles: Spent,
    pub code_reads: Spent,
    pub device: Spent,
    pub waits: Spent,
    pub safe_waits: Spent,
    pub flips: Spent,
    pub lookups: Spent,
}

/// Each part's count and nanoseconds.
struct Totals([(AtomicU64, AtomicU64); PARTS]);

impl Totals {
    const fn new() -> Self {
        Self([const { (AtomicU64::new(0), AtomicU64::new(0)) }; PARTS])
    }

    fn add(&self, part: Part, took: Duration) {
        let (count, nanoseconds) = &self.0[part as usize];
        count.fetch_add(1, Ordering::Relaxed);
        nanoseconds.fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
    }

    fn take(&self) -> Gfx10Times {
        let [
            buffers,
            draws,
            building,
            compiles,
            code_reads,
            device,
            waits,
            safe_waits,
            flips,
            lookups,
        ] = self.0.each_ref().map(|(count, nanoseconds)| Spent {
            count: count.swap(0, Ordering::Relaxed),
            time: Duration::from_nanos(nanoseconds.swap(0, Ordering::Relaxed)),
        });
        Gfx10Times {
            buffers,
            draws,
            building,
            compiles,
            code_reads,
            device,
            waits,
            safe_waits,
            flips,
            lookups,
        }
    }
}

static TOTALS: Totals = Totals::new();

/// Does `work` and adds its time to `part`.
pub(crate) fn timed<T>(part: Part, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = work();
    TOTALS.add(part, start.elapsed());
    result
}

/// The part a command's own time is counted in; `None` for one that isn't counted alone.
pub(crate) fn part(command: &Command<'_>) -> Option<Part> {
    match command {
        Command::Draw { .. } => Some(Part::Draws),
        Command::Wait { .. } => Some(Part::Waits),
        Command::WaitSafe { .. } => Some(Part::SafeWaits),
        Command::Flip { .. } => Some(Part::Flips),
        _ => None,
    }
}

/// Each part's count and time since the last call.
pub fn take_gfx10_times() -> Gfx10Times {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/gfx10_times.rs"]
mod tests;
