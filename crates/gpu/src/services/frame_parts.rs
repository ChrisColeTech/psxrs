//! What the renderer has spent since the run began, for the per-frame rows
//! (`PSXRS_LIFT_FRAMES`): a row is the difference between two of these. Always on: each part
//! is one more relaxed add where its phase is timed, and each count one add where its object
//! is made.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::measured::read_kinds::{READ_KINDS, read_kinds};
use super::phases::{MADE, Phase, ever};

/// The renderer's phases and first-use work since the run began. Programs include their
/// compiles (PS4). A PS5 draw's building is in `Gfx10Times`, not in these phases.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameParts {
    pub reads: Duration,
    pub programs: Duration,
    pub pipelines: Duration,
    pub batches: Duration,
    pub batch_waits: Duration,
    pub waits: Duration,
    pub modules: u64,
    pub pipelines_made: u64,
    /// Each kind of PS4 draw read's time and bytes, by `READ_KINDS`. They cross the phases:
    /// most are in `reads`; program code and some descriptors are read in `programs`.
    pub read_kinds: [(Duration, u64); READ_KINDS.len()],
}

impl FrameParts {
    /// What was spent between `earlier` and `self`.
    pub fn since(&self, earlier: &Self) -> Self {
        let kind = |index: usize| {
            let (now, then) = (self.read_kinds[index], earlier.read_kinds[index]);
            (now.0.saturating_sub(then.0), now.1.saturating_sub(then.1))
        };
        Self {
            reads: self.reads.saturating_sub(earlier.reads),
            programs: self.programs.saturating_sub(earlier.programs),
            pipelines: self.pipelines.saturating_sub(earlier.pipelines),
            batches: self.batches.saturating_sub(earlier.batches),
            batch_waits: self.batch_waits.saturating_sub(earlier.batch_waits),
            waits: self.waits.saturating_sub(earlier.waits),
            modules: self.modules.saturating_sub(earlier.modules),
            pipelines_made: self.pipelines_made.saturating_sub(earlier.pipelines_made),
            read_kinds: [0, 1, 2, 3, 4, 5, 6].map(kind),
        }
    }
}

/// Everything since the run began.
pub fn frame_parts() -> FrameParts {
    FrameParts {
        reads: ever(Phase::Reads),
        programs: ever(Phase::Programs),
        pipelines: ever(Phase::Pipelines),
        batches: ever(Phase::Batches),
        batch_waits: ever(Phase::BatchWaits),
        waits: ever(Phase::Waits),
        modules: MADE[0].load(Ordering::Relaxed),
        pipelines_made: MADE[1].load(Ordering::Relaxed),
        read_kinds: read_kinds(),
    }
}
