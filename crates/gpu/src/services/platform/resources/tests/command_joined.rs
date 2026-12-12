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

#[test]
fn submissions_reserved_together_run_in_their_order_and_each_is_proved_done() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let target = HostBuffer::read_back(&context, 16).expect("a buffer");
    let mut each: Vec<Commands> = (0..8)
        .map(|_| Commands::create(&context).expect("commands"))
        .collect();
    for round in 0..10_u32 {
        let mut dones = Vec::new();
        for (at, commands) in each.iter_mut().enumerate() {
            let buffer = commands.begin().expect("begun");
            fill(&context, buffer, target.buffer, round * 8 + at as u32);
            dones.push(commands.send_ahead().expect("handed over"));
        }
        // The first one's proof holds once the first is done, whatever it was joined with.
        each[0].wait_sent().expect("the first one's answer");
        assert!(dones[0].is_done());
        for commands in &mut each {
            commands.wait_sent().expect("its answer");
        }
        assert!(dones.iter().all(|done| done.is_done()));
        let words = target.bytes().as_chunks::<4>().0.iter();
        let words: Vec<u32> = words.map(|it| u32::from_le_bytes(*it)).collect();
        assert_eq!(words, [round * 8 + 7; 4], "the last reserved ran last");
    }
}
