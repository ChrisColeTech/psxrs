//! **Diagnostic, never for play.** With `PSXRS_DIAG_LANE_TIMES=1` each lane dispatch runs
//! alone (`compute_lane_run.rs`), and the device's time for it is summed by program: every
//! 2000 dispatches the twelve programs that took the most since the last print are printed,
//! with their dispatches and their time (docs/waves/L1-GFX7.md §7).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

const EVERY: u32 = 2000;
const SHOWN: usize = 12;

/// Whether the lane dispatches are timed one by one (read once).
pub(super) fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_LANE_TIMES").is_ok_and(|it| it == "1"))
}

#[derive(Default)]
struct Times {
    dispatches: u32,
    by_program: HashMap<u64, (u32, Duration)>,
}

/// Counts one lane dispatch of program `hash` that took `gpu` on the device.
pub(super) fn add(hash: u64, gpu: Option<Duration>) {
    if !wanted() {
        return;
    }
    static TIMES: OnceLock<Mutex<Times>> = OnceLock::new();
    let times = TIMES.get_or_init(Mutex::default);
    let mut times = times.lock().unwrap_or_else(PoisonError::into_inner);
    let entry = times.by_program.entry(hash).or_default();
    entry.0 += 1;
    entry.1 += gpu.unwrap_or_default();
    times.dispatches += 1;
    if times.dispatches < EVERY {
        return;
    }
    let mut ranked: Vec<_> = times.by_program.drain().collect();
    ranked.sort_by_key(|it| std::cmp::Reverse((it.1).1));
    let total: Duration = ranked.iter().map(|it| (it.1).1).sum();
    let top = ranked.iter().take(SHOWN);
    let listed: Vec<String> = top
        .map(|(hash, (count, gpu))| format!("{hash:016x} x{count} {:.1} ms", ms(*gpu)))
        .collect();
    eprintln!(
        "diag lane times: {} dispatches, {:.1} ms on the device; {}",
        times.dispatches,
        ms(total),
        listed.join("; ")
    );
    times.dispatches = 0;
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
