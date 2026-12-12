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
    /// Submitting a batch of recorded draws: ending it and the queue submit.
    Batches,
    /// Waiting for a sent batch's fence: a synchronous batch, a flight slot's retirement, or a
    /// pending end-of-pipe write.
    BatchWaits,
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
    /// The fps limit's wait after a flip's present (`pacing.rs`), before the flip completes.
    Limit,
    /// The command thread handing a draw to the binding thread, with any wait for room
    /// (`platform/lent_memory.rs`, `docs/waves/FLWIN-BIND.md`).
    HandOffs,
    /// The command thread waiting for the binding thread to end the draws handed to it.
    BindWaits,
    /// The binding thread's work on a draw outside its reads: recording it, its checks.
    Binds,
    /// The looking stage's first pass of a draw: its words and batched look (`binds.rs`).
    Looks,
}

const NAMES: [&str; 22] = [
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
    "batch-waits",
    "release-parts",
    "release-textures",
    "release-views",
    "release-samplers",
    "release-others",
    "limit",
    "hand-offs",
    "bind-waits",
    "binds",
    "looks",
];

/// Each phase's count and nanoseconds.
struct Totals([(AtomicU64, AtomicU64); NAMES.len()]);

impl Totals {
    const fn new() -> Self {
        Self([const { (AtomicU64::new(0), AtomicU64::new(0)) }; NAMES.len()])
    }

    fn timed<T>(&self, phase: Phase, counted: u64, work: impl FnOnce() -> T) -> T {
        let outer = measured::enter_phase();
        let start = Instant::now();
        let result = work();
        let all = start.elapsed();
        let took = all.saturating_sub(measured::leave_phase(outer, all));
        let (count, nanoseconds) = &self.0[phase as usize];
        count.fetch_add(counted, Ordering::Relaxed);
        nanoseconds.fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
        EVER[phase as usize].fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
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

/// Each phase's nanoseconds since the run began, never taken: the frame rows' differences.
static EVER: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// `phase`'s time since the run began.
pub(crate) fn ever(phase: Phase) -> Duration {
    Duration::from_nanos(EVER[phase as usize].load(Ordering::Relaxed))
}

/// Shader modules translated and Vulkan pipelines created since the run began (not kept ones).
pub(crate) static MADE: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// A shader module was translated.
pub(crate) fn module_translated() {
    MADE[0].fetch_add(1, Ordering::Relaxed);
}

/// The time psxrs's own translation took, GCN to SPIR-V (PS4 draw and wave modules, W3c).
pub(crate) static TRANSLATING: AtomicU64 = AtomicU64::new(0);

/// Translates one module, counted and timed. It is always in the frame: on the GPU command
/// thread, at the draw or dispatch that needs it.
pub(crate) fn translated<T>(work: impl FnOnce() -> T) -> T {
    module_translated();
    let start = Instant::now();
    let done = work();
    TRANSLATING.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
    in_frame("module translated", start);
    done
}

/// Modules translated and pipelines created in the frame, not ahead on a worker (W3c).
pub(crate) static IN_FRAME: AtomicU64 = AtomicU64::new(0);

/// Work done in the frame since `start`, counted and logged with its wall-clock time, so a
/// run's frames (`frames.csv`, stamped the same way) show which of them it fell in.
pub(crate) fn in_frame(what: &str, start: Instant) {
    IN_FRAME.fetch_add(1, Ordering::Relaxed);
    let unix = std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_millis();
    let took = start.elapsed().as_secs_f64() * 1000.0;
    eprintln!("in the frame: {what} at unix ms {unix}, {took:.1} ms");
}

/// A Vulkan pipeline was created.
pub(crate) fn pipeline_created() {
    MADE[1].fetch_add(1, Ordering::Relaxed);
}

/// Presents made so far: the frames that ended (`renderer/look_frame.rs`).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// The frames that have ended so far.
pub(crate) fn presents() -> u64 {
    PRESENTS.load(Ordering::Acquire)
}

/// Does `work` and adds its time to `phase`.
pub(crate) fn timed<T>(phase: Phase, work: impl FnOnce() -> T) -> T {
    if matches!(phase, Phase::Present) {
        measured::flip();
        PRESENTS.fetch_add(1, Ordering::AcqRel);
    }
    TOTALS.timed(phase, 1, work)
}

/// Charge an earlier dependency wait or submission without counting the batch twice.
pub(crate) fn timed_uncounted<T>(phase: Phase, work: impl FnOnce() -> T) -> T {
    TOTALS.timed(phase, 0, work)
}

/// Each phase's name, count and total time since the last call.
pub fn take_phases() -> Vec<(&'static str, u64, Duration)> {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/phases.rs"]
mod tests;
