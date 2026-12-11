//! The lane parts hold a frame's dispatches between settles: a settle waits for the device, so
//! the pool and the rings are sized past what First Light's pier asks of them in a frame
//! (docs/waves/FPS-FL.md step 9: 200 dispatches, more than 64 MiB of copies).
use std::sync::Arc;

use super::{LaneParts, SETS};
use crate::services::platform::Context;
use crate::services::platform::wave_stream::{RUNS, SLOTS};

#[test]
fn the_pool_holds_a_set_for_every_dispatch_the_stream_s_runs_hold() {
    assert_eq!(u64::from(SETS), SLOTS * RUNS);
}

#[test]
fn a_frame_s_copies_and_words_fit_and_the_ring_that_is_full_is_named() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("lane parts fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let mut parts = LaneParts::create(&context).expect("parts");
    assert_eq!(
        parts.full(96 << 20, 512 << 10),
        None,
        "96 MiB and 2 MiB of words fit"
    );
    assert_eq!(parts.scratch_slot(100 << 20), 0);
    assert_eq!(parts.full(64 << 20, 0), Some("lane scratch full"));
    assert_eq!(parts.full(1 << 20, 0), None);
    let words = vec![0u32; 1 << 20];
    assert_eq!(parts.word_slot(&words).1, 0);
    assert_eq!(parts.full(0, 16), Some("lane words full"));
}
