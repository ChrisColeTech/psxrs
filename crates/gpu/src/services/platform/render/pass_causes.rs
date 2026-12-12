//! **Diagnostic, never for play.** With `PSXRS_DIAG_PASSES=1`, each draw is counted by whether
//! it continued the open render pass (`pass.rs`) or why it began one, and the counts are
//! printed every 20,000 draws. A tile GPU loads and stores every attachment at each pass, so
//! what begins passes is what the device's time goes to.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::super::objects::DrawObjects;
use super::super::parts::Part;
use crate::services::renderer::request::DrawRequest;

const EVERY: u64 = 20_000;

fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_PASSES").is_ok_and(|it| it == "1"))
}

/// Counts a draw under `cause`: why it began a pass, or that it continued one.
pub(in crate::services::platform::render) fn count(cause: impl FnOnce() -> &'static str) {
    if !wanted() {
        return;
    }
    static COUNTS: Mutex<BTreeMap<&'static str, u64>> = Mutex::new(BTreeMap::new());
    let mut counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    *counts.entry(cause()).or_default() += 1;
    if counts.values().sum::<u64>().is_multiple_of(EVERY) {
        eprintln!("diag passes by cause: {counts:?}");
    }
}

/// `PSXRS_DIAG_PASS_LIST=<seconds>:<draws>`: that long after the first draw, and for that
/// many draws, each pass begun is printed with its cause, area, targets, part copies (their
/// source, size and the draws that write them) and its first draw's module sizes in words,
/// after the draws the pass before held. A Metal trace's encoders, in order, are then these
/// lines.
fn listed() -> Option<(Duration, u64)> {
    static ASKED: OnceLock<Option<(Duration, u64)>> = OnceLock::new();
    *ASKED.get_or_init(|| asked(&std::env::var("PSXRS_DIAG_PASS_LIST").ok()?))
}

/// The setting's wait and its count of draws; a setting that is not both lists nothing.
fn asked(setting: &str) -> Option<(Duration, u64)> {
    let (after, draws) = setting.split_once(':')?;
    let after: f64 = after.parse().ok()?;
    let wait = Duration::try_from_secs_f64(after).ok()?;
    Some((wait, draws.parse().ok()?))
}

/// Lists the draw under `cause` (see `listed`).
pub(in crate::services::platform::render) fn list(
    cause: impl FnOnce() -> &'static str,
    request: &DrawRequest,
    objects: &DrawObjects,
) {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    static DRAWS: AtomicU64 = AtomicU64::new(0);
    static HELD: AtomicU64 = AtomicU64::new(0);
    let Some((after, draws)) = listed() else {
        return;
    };
    if BEGAN.get_or_init(Instant::now).elapsed() < after
        || DRAWS.fetch_add(1, Ordering::Relaxed) >= draws
    {
        return;
    }
    let cause = cause();
    if cause == "continued" {
        HELD.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let held = HELD.swap(1, Ordering::Relaxed);
    let (area, depth) = (request.extent, request.depth.map(|it| it.target.address));
    let colors: Vec<u64> = (request.colors.iter().map(|it| it.target.address)).collect();
    let part = |it: &Part| {
        let extent = it.image.extent;
        (it.source, extent.width, extent.height, it.writes)
    };
    let parts: Vec<_> = objects.parts.iter().map(part).collect();
    let pixel = request.pixel.as_ref().map(|it| it.spirv.len());
    eprintln!(
        "diag pass: held {held} | {cause} | {}x{} colors {colors:x?} depth {depth:x?} parts \
         {parts:x?} sampled {:x?} vertex {} pixel {pixel:?}",
        area.width,
        area.height,
        objects.sampled_targets,
        request.vertex.spirv.len()
    );
}

#[cfg(test)]
mod tests {
    use super::{Duration, asked};

    #[test]
    fn a_pass_list_setting_is_a_wait_in_seconds_and_a_count_of_draws() {
        assert_eq!(asked("340:1500"), Some((Duration::from_secs(340), 1500)));
        assert_eq!(asked("0.5:2"), Some((Duration::from_millis(500), 2)));
        for wrong in ["340", "340:", ":1500", "-1:5", "nan:5", "1:-5", ""] {
            assert_eq!(asked(wrong), None, "{wrong:?}");
        }
    }
}
