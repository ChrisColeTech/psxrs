//! The device's clock (`PSXRS_DIAG_GPU_PSTATE=1`, docs/waves/ISSREF.md item 0). macOS lowers an
//! Apple GPU's performance state when it is busy but not full, and holds it there; a walk then
//! measures a slower device, not slower work. Each progress window reads the residency of the
//! GPU's performance states (IOReport's "GPU Stats" / "GPU Performance States" group, channel
//! `GPUPH`, readable without root) since the window before: how much of the time the device was
//! on, and at which states. State 0 is off; the highest index is the fastest.

use std::sync::{Mutex, OnceLock, PoisonError};

/// Whether the clock is read.
fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_GPU_PSTATE").is_ok_and(|it| it == "1"))
}

/// Residency in each state since the last window: index 0 off, then slowest to fastest.
pub(crate) fn summary(residency: &[i64]) -> Option<String> {
    let total: i64 = residency.iter().sum();
    let active: i64 = residency.iter().skip(1).sum();
    if total <= 0 || residency.len() < 2 {
        return None;
    }
    let top = residency.len() - 1;
    let weighted: f64 = (residency.iter().enumerate().skip(1))
        .map(|(at, ns)| at as f64 * *ns as f64)
        .sum();
    let mean = if active > 0 {
        weighted / active as f64
    } else {
        0.0
    };
    let share = |ns: i64| {
        if active > 0 {
            ns as f64 * 100.0 / active as f64
        } else {
            0.0
        }
    };
    let lower_half: i64 = residency.iter().take(top / 2 + 1).skip(1).sum();
    Some(format!(
        "lift progress gpu clock: active {:.0}%, mean state {mean:.1} of {top}, at the top \
         {:.0}% of active, in the lower half {:.0}%\n",
        active as f64 * 100.0 / total as f64,
        share(residency[top]),
        share(lower_half),
    ))
}

/// The progress line for the window since the last call; empty when the diagnostic is off or
/// the clock can't be read on this host.
pub fn gpu_pstate_line() -> String {
    if !on() {
        return String::new();
    }
    static READER: Mutex<Option<reader::Reader>> = Mutex::new(None);
    let mut reader = READER.lock().unwrap_or_else(PoisonError::into_inner);
    if reader.is_none() {
        *reader = reader::Reader::open();
    }
    let residency = reader.as_mut().and_then(reader::Reader::window);
    let line = residency.and_then(|it| summary(&it)).unwrap_or_default();
    let (filling, starts) = super::gpu_keepalive::state();
    match (line.strip_suffix('\n'), starts) {
        (Some(line), 1..) => format!("{line}; filler {}, {starts} starts\n", on_off(filling)),
        _ => line,
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

#[cfg(target_os = "macos")]
#[path = "gpu_pstate_reader.rs"]
pub(super) mod reader;

#[cfg(not(target_os = "macos"))]
pub(super) mod reader {
    /// No GPU performance states are read off macOS.
    pub(in crate::services::platform) struct Reader;

    impl Reader {
        pub(in crate::services::platform) fn open() -> Option<Self> {
            None
        }

        pub(in crate::services::platform) fn window(&mut self) -> Option<Vec<i64>> {
            None
        }
    }
}

#[cfg(test)]
#[path = "tests/gpu_pstate.rs"]
mod tests;
