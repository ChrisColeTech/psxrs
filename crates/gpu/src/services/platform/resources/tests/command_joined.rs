#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): submissions reserved one after another and joined by the submit
//! thread (`command_joined.rs`) run in the order reserved, each proved done by the timeline.

use std::sync::Arc;

use ash::vk;

use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, HostBuffer};

/// Fills the buffer's four words with `value`, after every transfer before it.
fn fill(context: &Context, buffer: vk::CommandBuffer, target: vk::Buffer, value: u32) {
    let barrier = vk::MemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
        .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
    let transfer = vk::PipelineStageFlags::TRANSFER;
    let flags = vk::DependencyFlags::empty();
    // SAFETY: the buffer is recording; the target outlives the submissions, waited for below.
    unsafe {
        let device = &context.device;
        device.cmd_pipeline_barrier(buffer, transfer, transfer, flags, &[barrier], &[], &[]);
        device.cmd_fill_buffer(buffer, target, 0, 16, value);
    }
}

/// In both forms of the queue (`Queue::joins`): joined, each is proved by the timeline; apart,
/// as on a driver that does not join, each by its own fence.
#[test]
fn submissions_reserved_together_run_in_their_order_and_each_is_proved_done() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    for joins in [true, false] {
        let context = Arc::new(Context::create_selected().expect("device"));
        context.queue.set_joins(joins);
        in_order(&context, joins);
    }
}

fn in_order(context: &Arc<Context>, joins: bool) {
    let target = HostBuffer::read_back(context, 16).expect("a buffer");
    let mut each: Vec<Commands> = (0..8)
        .map(|_| Commands::create(context).expect("commands"))
        .collect();
    for round in 0..10_u32 {
        let mut dones = Vec::new();
        for (at, commands) in each.iter_mut().enumerate() {
            let buffer = commands.begin().expect("begun");
            fill(context, buffer, target.buffer, round * 8 + at as u32);
            dones.push(commands.send_ahead().expect("handed over"));
        }
        // The first one's proof holds once the first is done, whatever it was joined with.
        each[0].wait_sent().expect("the first one's answer");
        assert!(dones[0].is_done());
        for commands in &mut each {
            commands.wait_sent().expect("its answer");
        }
        assert!(dones.iter().all(|done| done.is_done()));
        let proofs = each.iter().map(|commands| commands.fence.by_timeline());
        assert!(proofs.into_iter().all(|it| it == joins), "joins: {joins}");
        let words = target.bytes().as_chunks::<4>().0.iter();
        let words: Vec<u32> = words.map(|it| u32::from_le_bytes(*it)).collect();
        assert_eq!(words, [round * 8 + 7; 4], "the last reserved ran last");
    }
}

/// Each submission joined with others has its results proved by its own timeline value, and
/// its timestamps, read once its fence is waited for, counted for the reason it was given:
/// every one is measured, none lost to the later read.
#[test]
fn joined_submissions_times_are_counted_once_settled() {
    use crate::services::batch_times::take_batch_times;
    use crate::services::flushes::Flush;
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let target = HostBuffer::read_back(&context, 16).expect("a buffer");
    let mut each: Vec<Commands> = (0..8)
        .map(|_| Commands::create(&context).expect("commands"))
        .collect();
    let before = take_batch_times();
    let row = |times: &[crate::services::batch_times::BatchTimes]| {
        let found = times.iter().find(|it| it.reason == "target cleared");
        found.map_or((0, 0), |it| (it.batches, it.measured))
    };
    drop(before);
    for (at, commands) in each.iter_mut().enumerate() {
        let buffer = commands.begin().expect("begun");
        fill(&context, buffer, target.buffer, at as u32);
        commands.send_ahead().expect("handed over");
    }
    for commands in &mut each {
        commands.wait_sent().expect("its results");
        commands.count_timing(Flush::TargetCleared, None);
    }
    assert_eq!(words(&target), [7; 4], "the last joined ran last");
    for commands in &mut each {
        commands.settle().expect("settled");
    }
    let (batches, measured) = row(&take_batch_times());
    assert!(batches >= 8, "{batches} counted");
    assert_eq!(batches, measured, "every one measured");
}

fn words(target: &HostBuffer) -> Vec<u32> {
    let chunks = target.bytes().as_chunks::<4>().0.iter();
    chunks.map(|it| u32::from_le_bytes(*it)).collect()
}

/// A wave run is held for the draw batch after it. One waited for alone, its proof waited for,
/// or a submission made at once on the queue after it: each is answered, never left waiting
/// for a batch that doesn't come, and the run still runs first.
#[test]
fn a_held_run_is_sent_when_waited_for_or_when_the_queue_is_used_after_it() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let target = HostBuffer::read_back(&context, 16).expect("a buffer");
    let mut run = Commands::create(&context).expect("commands");
    let mut after = Commands::create(&context).expect("commands");
    for round in 0..10_u32 {
        let buffer = run.begin().expect("begun");
        fill(&context, buffer, target.buffer, round);
        let done = run.send_held().expect("held");
        match round % 3 {
            0 => run.wait_sent().expect("sent when waited for"),
            1 => done.wait().expect("its proof, waited for"),
            _ => {
                let buffer = after.begin().expect("begun");
                fill(&context, buffer, target.buffer, 100 + round);
                after
                    .submit(None, None)
                    .expect("a submission at once after it");
                run.wait_sent().expect("its answer");
                assert_eq!(words(&target), [100 + round; 4], "the run ran first");
                continue;
            }
        }
        run.wait_sent().expect("its answer");
        assert_eq!(words(&target), [round; 4]);
    }
}

/// A held run and the draw batch sent after it go together, in their order.
#[test]
fn a_held_run_goes_with_the_batch_after_it_in_its_order() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let target = HostBuffer::read_back(&context, 16).expect("a buffer");
    let mut run = Commands::create(&context).expect("commands");
    let mut batch = Commands::create(&context).expect("commands");
    for round in 0..10_u32 {
        let buffer = run.begin().expect("begun");
        fill(&context, buffer, target.buffer, round);
        let ran = run.send_held().expect("held");
        let buffer = batch.begin().expect("begun");
        fill(&context, buffer, target.buffer, 100 + round);
        let drawn = batch.send_ahead().expect("handed over");
        batch.wait_sent().expect("the batch's answer");
        assert!(ran.is_done(), "the run went with the batch, before it");
        run.wait_sent().expect("the run's answer");
        assert!(drawn.is_done());
        assert_eq!(words(&target), [100 + round; 4]);
    }
}
