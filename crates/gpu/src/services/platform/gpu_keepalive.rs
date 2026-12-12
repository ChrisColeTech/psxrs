//! Keeps an Apple GPU's clock up while a title runs (docs/waves/ISSREF.md item 0). macOS's GPU
//! performance controller clocks the GPU down when it is in use but not full, and holds it
//! there (First Light's pier: state 6.4 to 8 of 15 at 99 to 100% active, never at the top).
//! A filler (`os::GpuFill`: one small dispatch at a time on a Metal queue of its own) fills
//! the gaps. A thread reads the GPU's state residency twice a second (`gpu_pstate_reader.rs`)
//! and fills only while the GPU is in use but not full (50 to 98% active for 2 s), or already
//! slow without a frame-rate cap; every 10 s it stops for two samples to see what the title
//! does alone. With a cap the controller slows the GPU on purpose and the cap is still met, so
//! a capped run fills only when told to always. `PSXRS_GPU_KEEPALIVE=0`: off; `=2`: always.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::services::pacing::Pacer;

/// Loop steps a filler thread runs: about 0.4 ms of GPU time a dispatch when nothing else runs.
const STEPS: u32 = 20_000;
/// The residency is read this often.
const TICK: Duration = Duration::from_millis(500);
/// Below this mean state (of 15) a GPU that is full is still slow.
const SLOW_STATE: f64 = 8.0;

/// Whether the filler runs now, and how many times it was started.
static FILLING: AtomicBool = AtomicBool::new(false);
static STARTS: AtomicU64 = AtomicU64::new(0);

/// The filler's state for the progress line: on or off, and its starts so far.
pub(crate) fn state() -> (bool, u64) {
    (
        FILLING.load(Ordering::Relaxed),
        STARTS.load(Ordering::Relaxed),
    )
}

/// The share of time in any powered state, in percent, and the mean powered state.
pub(crate) fn activity(residency: &[i64]) -> Option<(f64, f64)> {
    let total: i64 = residency.iter().sum();
    let active: i64 = residency.iter().skip(1).sum();
    if total <= 0 {
        return None;
    }
    let weighted: f64 = (residency.iter().enumerate().skip(1))
        .map(|(at, ns)| *ns as f64 * at as f64)
        .sum();
    let mean = if active > 0 {
        weighted / active as f64
    } else {
        0.0
    };
    Some((100.0 * active as f64 / total as f64, mean))
}

/// When to fill, a tick at a time.
#[derive(Debug, Default)]
pub(crate) struct Controller {
    short_of_full: u32,
    filled_ticks: u32,
    probe_ticks: u32,
    filling: bool,
    /// Whether the filler was last told to fill.
    on: bool,
}

impl Controller {
    /// One tick's reading: `active` percent at mean state `state`, under a frame cap or not.
    /// Answers the change to make: `Some(true)` starts filling, `Some(false)` stops it.
    pub fn tick(&mut self, active: f64, state: f64, capped: bool) -> Option<bool> {
        let short = active >= 50.0 && (active < 98.0 || (!capped && state < SLOW_STATE));
        if self.filling {
            // Every 10 s: stop for two samples and look at the title alone.
            self.filled_ticks += 1;
            if self.filled_ticks >= 20 {
                self.filling = false;
                self.probe_ticks = 2;
                self.short_of_full = 0;
            }
        } else if self.probe_ticks > 0 {
            // The first sample still holds some filler work; the second decides.
            self.probe_ticks -= 1;
            if self.probe_ticks == 0 && short {
                self.filling = true;
            }
        } else {
            self.short_of_full = if short { self.short_of_full + 1 } else { 0 };
            if self.short_of_full >= 4 {
                self.filling = true;
            }
        }
        if self.filling == self.on {
            return None;
        }
        self.on = self.filling;
        if self.on {
            self.filled_ticks = 0;
        }
        Some(self.on)
    }
}

/// Starts the filler, once a process, where the host can make it.
pub(crate) fn start(pacing: &Arc<Pacer>) {
    static STARTED: OnceLock<()> = OnceLock::new();
    let pacing = Arc::clone(pacing);
    STARTED.get_or_init(|| run(pacing));
}

#[cfg(target_os = "macos")]
fn run(pacing: Arc<Pacer>) {
    let mode = std::env::var("PSXRS_GPU_KEEPALIVE").unwrap_or_default();
    if mode == "0" {
        return;
    }
    let Some(fill) = os::GpuFill::create(STEPS) else {
        eprintln!("gpu: GPU keep-alive off (the filler could not be made)");
        return;
    };
    let set = move |on: bool| {
        FILLING.store(on, Ordering::Relaxed);
        fill.set(on);
    };
    if mode == "2" {
        eprintln!("gpu: GPU keep-alive always on ({STEPS} steps)");
        STARTS.fetch_add(1, Ordering::Relaxed);
        set(true);
        return;
    }
    let Some(mut reader) = super::gpu_pstate::reader::Reader::open() else {
        eprintln!("gpu: GPU keep-alive off (no GPU performance-state report)");
        return;
    };
    eprintln!("gpu: GPU keep-alive when the GPU is short of full ({STEPS} steps)");
    let watch = move || {
        let mut control = Controller::default();
        loop {
            std::thread::sleep(TICK);
            let reading = reader.window().and_then(|it| activity(&it));
            let Some((active, state)) = reading else {
                continue;
            };
            let change = control.tick(active, state, pacing.fps() > 0);
            if change == Some(true) {
                STARTS.fetch_add(1, Ordering::Relaxed);
            }
            if let Some(on) = change {
                set(on);
            }
        }
    };
    let spawned = std::thread::Builder::new()
        .name("gpu-keepalive".into())
        .spawn(watch);
    if let Err(error) = spawned {
        eprintln!("gpu: GPU keep-alive off ({error})");
    }
}

#[cfg(not(target_os = "macos"))]
fn run(_pacing: Arc<Pacer>) {}

#[cfg(test)]
#[path = "tests/gpu_keepalive.rs"]
mod tests;
