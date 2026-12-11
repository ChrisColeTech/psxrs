//! Diagnostic checking policy. A/B alternates full checking and skipping within one run;
//! each switch is timestamped, and frame analysis excludes transitions.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::constants::objects::{
    COMPUTE_TEXEL_AB_ENV, COMPUTE_TEXEL_AB_SECONDS, COMPUTE_TEXEL_CHECK_ENV,
};

pub(super) fn checking() -> bool {
    static CHECK: OnceLock<bool> = OnceLock::new();
    static AB: OnceLock<Option<Instant>> = OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(u64::MAX);
    let check = *CHECK.get_or_init(|| std::env::var_os(COMPUTE_TEXEL_CHECK_ENV).is_some());
    let ab = AB.get_or_init(|| std::env::var_os(COMPUTE_TEXEL_AB_ENV).map(|_| Instant::now()));
    let full = check || crate::services::watch_check::checking();
    let Some(start) = ab.filter(|_| !full) else {
        return full;
    };
    let group = start.elapsed().as_secs() / COMPUTE_TEXEL_AB_SECONDS;
    let check = group.is_multiple_of(2);
    if LAST.swap(group, Ordering::Relaxed) != group {
        let unix = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_millis();
        let mode = if check { "check" } else { "skip" };
        eprintln!("compute texel A/B unix_ms {unix}: group {group} {mode}");
    }
    check
}
