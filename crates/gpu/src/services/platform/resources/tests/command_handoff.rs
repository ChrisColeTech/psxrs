#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a submit made on the submit thread (`command_handoff.rs`).

use std::sync::Arc;

use ash::vk;

use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, HostBuffer};

/// Fills the first `words` words of `target` with `value`, after every transfer before it.
fn fill(context: &Context, buffer: vk::CommandBuffer, target: vk::Buffer, words: u64, value: u32) {
    let barrier = vk::MemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
        .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
    let transfer = vk::PipelineStageFlags::TRANSFER;
    let flags = vk::DependencyFlags::empty();
    // SAFETY: the buffer is recording; the target outlives the submission, which is waited for.
    unsafe {
        let device = &context.device;
        device.cmd_pipeline_barrier(buffer, transfer, transfer, flags, &[barrier], &[], &[]);
        device.cmd_fill_buffer(buffer, target, 0, words * 4, value);
    }
}

fn words(target: &HostBuffer) -> Vec<u32> {
    let chunks = target.bytes().as_chunks::<4>().0.iter();
    chunks.map(|it| u32::from_le_bytes(*it)).collect()
}

/// Batches sent ahead, each followed by a submission made at once on this thread, which
/// overwrites part of what the batch wrote: the device runs them in the order sent, the
/// later one last, and each batch's own answer is waited for.
#[test]
fn a_batch_sent_ahead_runs_before_the_submissions_after_it() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let target = HostBuffer::read_back(&context, 16).expect("a buffer");
    let mut ahead = Commands::create(&context).expect("commands");
    let mut after = Commands::create(&context).expect("commands");
    // Both forms: with the timeline wait, and without it, as on a driver that chains the
    // queue's encoders (`Queue::chained`; with psxrs's MoltenVK the chain orders them).
    let chained = context.queue.chained();
    for round in 0..40_u32 {
        context.queue.set_chained(round >= 20);
        let buffer = ahead.begin().expect("begun");
        fill(&context, buffer, target.buffer, 4, 100 + round);
        let done = ahead.send_ahead().expect("handed over");
        let buffer = after.begin().expect("begun");
        fill(&context, buffer, target.buffer, 2, round);
        after.submit(None, None).expect("submitted after it");
        ahead.wait_sent().expect("the batch's answer");
        assert!(done.is_done(), "its fence was signalled");
        assert_eq!(words(&target), [round, round, 100 + round, 100 + round]);
    }
    context.queue.set_chained(chained);
}
