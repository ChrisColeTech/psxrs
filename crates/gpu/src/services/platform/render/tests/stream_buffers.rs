#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): the device's copies of kept streams (BATCH.md, W-BATCH (c)), on
//! physical device 1. Run these with the validation layer too. The covering program reads no
//! vertex input, so every picture is red whatever the stream holds; what the device holds is
//! read back through a device copy.

use std::sync::Arc;

use ash::vk;

use super::super::RenderDevice;
use super::super::draw_memory::lengths;
use super::super::requests::{AT, RED, SIDE, device, draw};
use super::StreamBuffers;
use crate::constants::STREAM_BLOCK_BYTES;
use crate::services::flushes::Flush;
use crate::services::platform::resources::{Commands, HostBuffer, Piece, is_device_local};
use crate::services::renderer::request::{DrawRequest, StreamBytes, VertexStream};

const LENGTH: usize = 4096;

fn bytes(seed: u8) -> Arc<[u8]> {
    (0..LENGTH)
        .map(|index| (index as u8).wrapping_mul(seed) ^ seed)
        .collect()
}

fn with(bytes: StreamBytes) -> DrawRequest {
    let mut request = draw((AT, SIDE), RED, SIDE);
    request.streams.push(VertexStream {
        location: 0,
        format: vk::Format::R32G32B32A32_SFLOAT,
        stride: 16,
        offset: 0,
        per_instance: false,
        bytes,
    });
    request
}

fn first_kept(draw: &super::super::DrawObjects) -> Arc<Piece> {
    Arc::clone(draw.kept_streams.first().expect("a kept stream"))
}

/// The copy the batch's last draw binds.
fn bound(device: &RenderDevice) -> Arc<Piece> {
    first_kept(device.batch.draws.last().expect("a draw"))
}

/// What the device holds in `piece` once the uploads recorded so far are sent, copied out on
/// commands of its own, which the device runs after them.
fn read(device: &mut RenderDevice, piece: &Piece) -> Vec<u8> {
    device.held.streams.send().expect("uploads sent");
    let context = &device.context;
    let staging = HostBuffer::read_back(context, LENGTH as u64).expect("staging");
    let mut commands = Commands::create(context).expect("commands");
    let region = vk::BufferCopy::default()
        .src_offset(piece.offset)
        .size(LENGTH as u64);
    let seen = vk::MemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
        .dst_access_mask(vk::AccessFlags::HOST_READ);
    let (from, to) = (
        vk::PipelineStageFlags::TRANSFER,
        vk::PipelineStageFlags::HOST,
    );
    let copied = commands.run(None, None, |buffer| {
        // SAFETY: the piece holds LENGTH bytes and the staging buffer has room for them; both
        // outlive the submission, which `run` waits for.
        unsafe {
            let device = &context.device;
            device.cmd_copy_buffer(buffer, piece.block.buffer, staging.buffer, &[region]);
            let none = vk::DependencyFlags::empty();
            device.cmd_pipeline_barrier(buffer, from, to, none, &[seen], &[], &[]);
        }
        Ok(())
    });
    copied.expect("copied");
    staging.bytes()[..LENGTH].to_vec()
}

fn apart(one: &Piece, other: &Piece) -> bool {
    one.block.buffer != other.block.buffer
        || one.offset >= other.offset + other.room
        || other.offset >= one.offset + one.room
}

fn red(device: &mut RenderDevice) {
    device.finish(Flush::Wait).expect("finished");
    let found = device.read_target(AT, SIDE, SIDE).expect("read");
    let found = found.expect("a drawn target");
    let red = RED.map(|value| value as u8 * 255);
    assert!(found.as_chunks::<4>().0.iter().all(|texel| *texel == red));
}

/// A kept stream is bound from a copy in the device's own memory, which holds its bytes once
/// the uploads are sent, before the batch is, and it takes no draw memory. The
/// same `Arc` binds the same copy and is uploaded once; equal bytes in another `Arc` are
/// another copy. A read stream still goes through draw memory.
#[test]
fn a_kept_stream_is_bound_from_its_copy_uploaded_once() {
    let Some(mut device) = device() else { return };
    let kept = bytes(3);
    let request = with(StreamBytes::Kept(Arc::clone(&kept)));
    assert_eq!(lengths(&request).count(), 0, "nothing for draw memory");
    device.record(&request).expect("drawn");
    let first = bound(&device);
    let types = &device.context.memory;
    assert!(
        is_device_local(types, first.block.memory_type),
        "{:?}",
        first.block
    );
    assert_eq!(
        read(&mut device, &first),
        *kept,
        "before the batch is submitted"
    );
    for _ in 0..2 {
        device.record(&request).expect("drawn");
        assert!(Arc::ptr_eq(&bound(&device), &first), "the same copy");
    }
    assert_eq!(device.held.streams.uploads_made, 1);
    let equal: Arc<[u8]> = kept.iter().copied().collect();
    device
        .record(&with(StreamBytes::Kept(equal)))
        .expect("drawn");
    let other = bound(&device);
    assert!(apart(&other, &first), "another copy");
    assert_eq!(device.held.streams.uploads_made, 2);
    let read_stream = with(StreamBytes::Read(kept.to_vec()));
    assert_eq!(lengths(&read_stream).count(), 1, "the stream");
    device.record(&read_stream).expect("drawn");
    let last = device.batch.draws.last().expect("a draw");
    assert!(last.kept_streams.is_empty());
    assert!(
        last.vertex_buffers[0].buffer != first.block.buffer,
        "in draw memory"
    );
    assert_eq!(read(&mut device, &first), *kept, "never written again");
    red(&mut device);
}

/// The uploads of a batch's copies are recorded with its draws and sent ahead of it, and
/// nothing waits for them: the batch is in flight when the device already holds every copy.
#[test]
fn uploads_are_sent_with_their_batch_and_not_waited_for() {
    let Some(mut device) = device() else { return };
    let kept = [3, 5].map(bytes);
    for bytes in &kept {
        let request = with(StreamBytes::Kept(Arc::clone(bytes)));
        device.record_overlapped(&request).expect("drawn");
    }
    let pieces: Vec<Arc<Piece>> = device.batch.draws.iter().map(first_kept).collect();
    assert!(device.held.streams.unsent(), "recorded, not sent");
    assert!(!device.sent_unwaited());
    device.send(Flush::Full).expect("sent");
    assert!(!device.held.streams.unsent(), "sent ahead of the batch");
    assert!(device.sent_unwaited(), "and the batch not waited for");
    for (piece, bytes) in pieces.iter().zip(&kept) {
        assert_eq!(read(&mut device, piece), **bytes);
    }
    red(&mut device);
}

/// A copy let go while a draw of the open batch binds it stays the draw's, unchanged, and its
/// range isn't given to another copy until the batch has finished. Then it is free again.
#[test]
fn a_copy_let_go_mid_batch_lives_until_the_fence() {
    let Some(mut device) = device() else { return };
    device.held.streams.limit = 1;
    let first = bytes(5);
    device
        .record(&with(StreamBytes::Kept(Arc::clone(&first))))
        .expect("drawn");
    let held = bound(&device);
    assert!(device.held.streams.held(&first).is_none(), "let go at once");
    assert_eq!(Arc::strong_count(&held), 2, "the draw's and this test's");
    for seed in [7, 9] {
        device
            .record(&with(StreamBytes::Kept(bytes(seed))))
            .expect("drawn");
        assert!(
            apart(&bound(&device), &held),
            "seed {seed}: its range is still taken"
        );
        assert_eq!(read(&mut device, &held), *first, "seed {seed}: unchanged");
    }
    red(&mut device);
    assert_eq!(
        Arc::strong_count(&held),
        1,
        "the draw let it go at its fence"
    );
    let (block, offset) = (held.block.buffer, held.offset);
    drop(held);
    device
        .record(&with(StreamBytes::Kept(bytes(11))))
        .expect("drawn");
    let again = bound(&device);
    assert_eq!(
        (again.block.buffer, again.offset),
        (block, offset),
        "free again"
    );
    red(&mut device);
}

/// Over its limit, it lets go first of the copies whose bytes nothing else holds, even ones
/// used more recently, then of the least used; and frees the blocks no copy holds.
#[test]
fn copies_nothing_can_bring_again_go_first() {
    let Some(device) = device() else { return };
    let mut streams = StreamBuffers::create(&device.context).expect("streams");
    let [older, newer, last] = [3, 5, 7].map(bytes);
    // A copy costs its room and the host bytes it pins.
    let cost = streams.bind(&older).expect("bound").room + LENGTH as u64;
    streams.limit = cost * 14 / 5;
    streams.bind(&newer).expect("bound");
    drop(newer);
    streams.bind(&last).expect("bound");
    assert!(
        streams.held(&older).is_some(),
        "used less recently, but wanted"
    );
    assert!(streams.held(&last).is_some());
    assert_eq!(streams.uploads_made, 3);
    let large: Arc<[u8]> = vec![1; STREAM_BLOCK_BYTES as usize + 1].into();
    streams.limit = u64::MAX;
    streams.bind(&large).expect("bound");
    assert_eq!(streams.blocks().blocks().len(), 2, "a block of its own");
    drop([older, last, large]);
    streams.limit = 1;
    let piece = streams.bind(&bytes(9)).expect("bound");
    let blocks = streams.blocks().blocks();
    assert_eq!(blocks.len(), 1, "the large one's block is freed");
    assert!(Arc::ptr_eq(&blocks[0], &piece.block));
    assert_eq!(blocks[0].size, STREAM_BLOCK_BYTES);
    drop(piece);
    assert!(blocks[0].is_empty(), "nothing held");
}
