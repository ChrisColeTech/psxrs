//! The device's copies of a lane dispatch's ranges not bound in place (`wave_lane_places.rs`):
//! into their scratch slots before it, after the work before has written them, and the stored
//! ones back to guest memory after it, before the work after reads them.

use ash::vk;

use super::super::batch::barrier;
use super::places::Place;

type Access = vk::AccessFlags;
type Stage = vk::PipelineStageFlags;

/// Each copied range's spans into its slot, the slot zeroed first when it is padded.
pub(super) fn copy_in(
    device: &ash::Device,
    command: vk::CommandBuffer,
    scratch: vk::Buffer,
    places: &[Place],
) {
    let mut slots = Vec::new();
    let copies: Vec<_> = (places.iter())
        .filter_map(|place| match place {
            Place::Copied {
                spans,
                slot,
                size,
                filled,
            } => Some((spans, *slot, filled.then_some(*size))),
            // A kept copy was made by an earlier dispatch of the run (`wave_lane_kept.rs`).
            Place::Direct { .. } | Place::Kept { .. } => None,
        })
        .filter(|(_, slot, _)| first_at(&mut slots, *slot))
        .collect();
    if copies.is_empty() {
        return;
    }
    let both = Access::TRANSFER_READ | Access::TRANSFER_WRITE;
    let before = Access::SHADER_WRITE | Access::TRANSFER_WRITE;
    let stages = (Stage::COMPUTE_SHADER | Stage::TRANSFER, Stage::TRANSFER);
    barrier(device, command, (before, both), stages);
    let mut filled = false;
    for (_, slot, size) in &copies {
        if let Some(size) = size {
            // SAFETY: the slot is inside the scratch ring, 4-byte aligned, this dispatch's
            // alone, and its size a multiple of 4 (`slot_bytes`).
            unsafe { device.cmd_fill_buffer(command, scratch, *slot, *size, 0) };
            filled = true;
        }
    }
    if filled {
        let write = (Access::TRANSFER_WRITE, Access::TRANSFER_WRITE);
        barrier(device, command, write, (Stage::TRANSFER, Stage::TRANSFER));
    }
    for (spans, slot, _) in &copies {
        let mut at = *slot;
        for &(buffer, offset, bytes) in spans.iter() {
            let region = [vk::BufferCopy::default()
                .src_offset(offset)
                .dst_offset(at)
                .size(bytes)];
            // SAFETY: the span is inside its imported piece and the slot inside the ring.
            unsafe { device.cmd_copy_buffer(command, buffer, scratch, &region) };
            at += bytes;
        }
    }
    let shader = Access::SHADER_READ | Access::SHADER_WRITE;
    let stages = (Stage::TRANSFER, Stage::COMPUTE_SHADER);
    barrier(device, command, (Access::TRANSFER_WRITE, shader), stages);
}

/// The stored copied ranges back to guest memory.
pub(super) fn copy_back(
    device: &ash::Device,
    command: vk::CommandBuffer,
    scratch: vk::Buffer,
    back: &[&Place],
) {
    let mut slots = Vec::new();
    let copies: Vec<_> = (back.iter())
        .filter_map(|place| match place {
            Place::Copied { spans, slot, .. } if !spans.is_empty() => Some((spans, *slot)),
            _ => None,
        })
        .filter(|(_, slot)| first_at(&mut slots, *slot))
        .collect();
    if copies.is_empty() {
        return;
    }
    let read = (Access::SHADER_WRITE, Access::TRANSFER_READ);
    barrier(
        device,
        command,
        read,
        (Stage::COMPUTE_SHADER, Stage::TRANSFER),
    );
    for (spans, slot) in copies {
        let mut at = slot;
        for &(buffer, offset, bytes) in spans.iter() {
            let region = [vk::BufferCopy::default()
                .src_offset(at)
                .dst_offset(offset)
                .size(bytes)];
            // SAFETY: as in `copy_in`, the other way.
            unsafe { device.cmd_copy_buffer(command, scratch, buffer, &region) };
            at += bytes;
        }
    }
    let shader = Access::SHADER_READ | Access::SHADER_WRITE;
    let all = shader | Access::TRANSFER_READ | Access::TRANSFER_WRITE;
    let stages = (Stage::TRANSFER, Stage::COMPUTE_SHADER | Stage::TRANSFER);
    barrier(device, command, (Access::TRANSFER_WRITE, all), stages);
}

/// Whether `slot` is copied for the first time here: the same range bound twice shares one
/// slot (`places::same_range`), and is copied in once and back once.
pub(super) fn first_at(seen: &mut Vec<u64>, slot: u64) -> bool {
    let first = !seen.contains(&slot);
    seen.push(slot);
    first
}
