#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a queued draw's pipeline resolved once (`pipeline_resolved.rs`).

use std::sync::Arc;

use crate::services::platform::render::requests::{RED, SIDE, device, draw};

/// A draw is resolved before its pipeline is built; once its draw has built it, an equal draw
/// takes that pipeline, and the one after it takes it again with no look (the same key's
/// `Arc`). A draw that differs is looked up, and leaves the kept one in place.
#[test]
fn an_equal_draw_after_a_built_one_takes_its_pipeline_without_a_look() {
    let Some(mut device) = device() else { return };
    let bank = device.pipelines();
    let request = draw((0x10_0000, SIDE), RED, SIDE);
    let mut last = None;
    let first = bank.resolve(&request, &mut last);
    assert!(first.pipeline.is_none(), "built before its draw");
    assert!(last.is_none(), "an unbuilt pipeline is not kept");
    device.record_resolved(&request, first).expect("the draw");
    let built = bank.resolve(&request, &mut last);
    let pipeline = built.pipeline.clone().expect("built at its draw");
    let again = bank.resolve(&request, &mut last);
    assert!(Arc::ptr_eq(&again.key, &built.key), "looked up again");
    let kept = again.pipeline.as_ref().expect("kept");
    assert!(Arc::ptr_eq(kept, &pipeline));
    let mut other = draw((0x10_0000, SIDE), RED, SIDE);
    other.viewport.max_depth = 0.5;
    let other = bank.resolve(&other, &mut last);
    assert!(other.pipeline.is_none() && !Arc::ptr_eq(&other.key, &built.key));
    let kept = last.as_ref().expect("still kept");
    assert!(Arc::ptr_eq(&kept.key, &built.key));
}

/// The recorder takes the resolved pipeline only when the draw's feedback layouts are its
/// key's: another feedback is another pipeline.
#[test]
fn a_draw_whose_feedback_differs_takes_the_pipeline_of_its_own_key() {
    let Some(mut device) = device() else { return };
    let bank = device.pipelines();
    let request = draw((0x10_0000, SIDE), RED, SIDE);
    let mut last = None;
    let first = bank.resolve(&request, &mut last);
    device.record_resolved(&request, first).expect("the draw");
    let built = bank.resolve(&request, &mut last);
    let pipeline = built.pipeline.clone().expect("built at its draw");
    let same = bank.take_resolved(built.clone(), (false, false));
    assert!(Arc::ptr_eq(&same.expect("taken"), &pipeline));
    if device.context.supported.feedback_loop {
        let other = bank.take_resolved(built, (true, false)).expect("built");
        assert!(!Arc::ptr_eq(&other, &pipeline));
    }
}
