//! Where the renderer's time goes: each phase's count and total since they were last taken,
//! for a developer's progress line. Phases do not overlap.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::measured;

#[derive(Clone, Copy)]
pub(crate) enum Phase {
    /// Reading a draw's two programs from guest memory and compiling them.
    Programs,
    /// Reading the draw's buffers and textures from guest memory.
    Reads,
    /// Comparing a texture with its kept bytes, and making its image when they differ.
    Textures,
    /// Creating the pipeline.
    Pipelines,
    /// Recording a draw.
    Draws,
    /// Reading the frame last shown back, for a capture or a frame dump.
    ReadBack,
    /// Copying a flip's picture to the swapchain and presenting it.
    Present,
    /// Waiting for the renderer, which a submit or a flip on another thread has.
    Waits,
    /// Making a draw's buffers, each with memory of its own.
    Buffers,
    /// Releasing what a batch's draws owned that the phases below don't: descriptor pools,
    /// draw-memory places and shared pipelines.
    Releases,
    /// Submitting a batch of recorded draws and waiting for the device. It counts the batches
    /// waited for; a submit that doesn't wait adds its time only (`timed_uncounted`).
    Batches,
    /// Releasing a batch's copies of target parts (an image and its memory each).
    ReleaseParts,
    /// Letting go of a batch's textures (an image is destroyed when it was the last holder).
    ReleaseTextures,
    /// Destroying a batch's image views.
    ReleaseViews,
    /// Destroying a batch's samplers.
    ReleaseSamplers,
    /// Letting go of a batch's kept-stream pieces, and its query pools.
    ReleaseOthers,
}

const NAMES: [&str; 16] = [
    "programs",
    "reads",
    "textures",
    "pipelines",
    "draws",
    "read-back",
    "present",
    "waits",
    "buffers",
    "releases",
    "batches",
    "release-parts",
    "release-textures",
    "release-views",
    "release-samplers",
    "release-others",
];

/// Each phase's count and nanoseconds.
struct Totals([(AtomicU64, AtomicU64); NAMES.len()]);

impl Totals {
    const fn new() -> Self {
        Self([const { (AtomicU64::new(0), AtomicU64::new(0)) }; NAMES.len()])
    }

    fn timed<T>(&self, phase: Phase, counted: bool, work: impl FnOnce() -> T) -> T {
        let outer = measured::enter_phase();
        let start = Instant::now();
        let result = work();
        let all = start.elapsed();
        let took = all.saturating_sub(measured::leave_phase(outer, all));
        let (count, nanoseconds) = &self.0[phase as usize];
        count.fetch_add(u64::from(counted), Ordering::Relaxed);
        nanoseconds.fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
        result
    }

    fn take(&self) -> Vec<(&'static str, u64, Duration)> {
        let each = NAMES.iter().zip(&self.0);
        let each = each.map(|(name, (count, nanoseconds))| {
            let total = Duration::from_nanos(nanoseconds.swap(0, Ordering::Relaxed));
            (*name, count.swap(0, Ordering::Relaxed), total)
        });
        each.collect()
    }
}

static TOTALS: Totals = Totals::new();

/// Does `work` and adds its time to `phase`.
pub(crate) fn timed<T>(phase: Phase, work: impl FnOnce() -> T) -> T {
    if matches!(phase, Phase::Present) {
        measured::flip();
    }
    TOTALS.timed(phase, true, work)
}

/// As `timed`, adding to the phase's time but not to its count.
pub(crate) fn timed_uncounted<T>(phase: Phase, work: impl FnOnce() -> T) -> T {
    TOTALS.timed(phase, false, work)
}

/// Each phase's name, count and total time since the last call.
pub fn take_phases() -> Vec<(&'static str, u64, Duration)> {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/phases.rs"]
mod tests;
