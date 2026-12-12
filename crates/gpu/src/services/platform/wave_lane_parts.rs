//! What the wave runner keeps for the lane-path dispatches it records (`wave_lane.rs`): each
//! module's pipeline, a pool of descriptor sets (one per dispatch, all freed at the settle
//! that waits for them), a scratch ring the device copies the ranges it can't bind in place
//! into, and a host ring of word blocks.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::super::super::compute_objects::Objects;
use super::super::super::context::{Context, vk_error};
use super::super::super::resources::{HostBuffer, LocalBuffer};
use super::super::super::wave_bank::Kinds;
use super::super::super::wave_stream::{RUNS, SLOTS};
use super::kept::Kept;
use crate::model::Error;

/// The sets one pool holds: as many as the stream's runs hold dispatches (`wave_stream.rs`),
/// so the pool is not what ends a stretch. A set is freed only at a settle with nothing in
/// flight, and each settle waits for the device: First Light's pier has 200 lane dispatches a
/// frame, and 256 sets and 32 MiB of scratch each ran out more than once a frame
/// (docs/waves/FPS-FL.md step 9).
const SETS: u32 = (SLOTS * RUNS) as u32;
/// Each kind of descriptor's count in the pool: buffers are many per set, images few.
const BUFFERS_PER_SET: u32 = 32;
const IMAGES: u32 = 2 * SETS;
/// The scratch ring's and the word ring's bytes.
const SCRATCH_BYTES: u64 = 128 << 20;
const LOCAL_SCRATCH_BYTES: u64 = 256 << 20;
const WORD_BYTES: u64 = 4 << 20;

pub(in crate::services::platform) struct LaneParts {
    context: Arc<Context>,
    /// By module key and binding kinds.
    pub pipelines: HashMap<(u64, Kinds), Objects>,
    pool: vk::DescriptorPool,
    pub scratch: LocalBuffer,
    scratch_used: u64,
    words: HostBuffer,
    words_used: u64,
    /// Sets taken since the last reset.
    sets: u32,
    storage_align: u64,
    uniform_align: u64,
    /// The open run's copies its later dispatches bind again (`wave_lane_kept.rs`).
    pub kept: Kept,
}

impl LaneParts {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        let (storage, uniform) = (
            vk::DescriptorType::STORAGE_BUFFER,
            vk::DescriptorType::UNIFORM_BUFFER,
        );
        let counts = [
            (storage, SETS * BUFFERS_PER_SET),
            (uniform, SETS),
            (vk::DescriptorType::SAMPLED_IMAGE, IMAGES),
            (vk::DescriptorType::STORAGE_IMAGE, IMAGES),
            (vk::DescriptorType::SAMPLER, IMAGES),
        ];
        let sizes = counts.map(|(kind, count)| {
            vk::DescriptorPoolSize::default()
                .ty(kind)
                .descriptor_count(count)
        });
        let info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(SETS)
            .pool_sizes(&sizes);
        // SAFETY: the sizes outlive the call; the pool is released in Drop.
        let pool = unsafe { context.device.create_descriptor_pool(&info, None) }
            .map_err(|error| vk_error("descriptor-pool creation", error))?;
        let copies = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST;
        // A card with memory of its own copies what a module only reads (`copy_plan`).
        let local = context.properties.device_type == vk::PhysicalDeviceType::DISCRETE_GPU;
        let scratch_bytes = if local {
            LOCAL_SCRATCH_BYTES
        } else {
            SCRATCH_BYTES
        };
        let made = (
            LocalBuffer::create(context, scratch_bytes, copies),
            HostBuffer::create(context, WORD_BYTES, vk::BufferUsageFlags::UNIFORM_BUFFER),
        );
        let destroy = || {
            // SAFETY: the pool was made above and nothing uses it.
            unsafe { context.device.destroy_descriptor_pool(pool, None) }
        };
        let (scratch, words) = match made {
            (Ok(scratch), Ok(words)) => (scratch, words),
            (Err(error), _) | (_, Err(error)) => {
                destroy();
                return Err(error);
            }
        };
        let limits = &context.properties.limits;
        Ok(Self {
            context: Arc::clone(context),
            pipelines: HashMap::new(),
            pool,
            scratch,
            scratch_used: 0,
            words,
            words_used: 0,
            sets: 0,
            storage_align: limits.min_storage_buffer_offset_alignment.max(4),
            uniform_align: limits.min_uniform_buffer_offset_alignment.max(4),
            kept: Kept::default(),
        })
    }

    /// The storage alignment a binding's offset must have.
    pub fn storage_align(&self) -> u64 {
        self.storage_align
    }

    /// The bytes the scratch ring holds.
    pub fn scratch_bytes(&self) -> u64 {
        self.scratch.size
    }

    /// The ring that `scratch` bytes of copies (each rounded to the alignment) or `words`
    /// words no longer fit in before the next settle, by the name its retirement is counted
    /// under; `None` when both fit.
    pub fn full(&self, scratch: u64, words: usize) -> Option<&'static str> {
        let words = (words as u64 * 4).next_multiple_of(self.uniform_align);
        if self.scratch_used + scratch > self.scratch.size {
            return Some("lane scratch full");
        }
        (self.words_used + words > self.words.size).then_some("lane words full")
    }

    /// The next scratch slot of `bytes`: its offset.
    pub fn scratch_slot(&mut self, bytes: u64) -> u64 {
        let at = self.scratch_used;
        self.scratch_used += bytes.next_multiple_of(self.storage_align);
        at
    }

    /// Writes `words` into the next slot of the word ring: its buffer, offset and bytes.
    pub fn word_slot(&mut self, words: &[u32]) -> (vk::Buffer, u64, u64) {
        let (at, bytes) = (self.words_used, words.len() as u64 * 4);
        self.words_used += bytes.next_multiple_of(self.uniform_align);
        let slot = self.words.bytes_mut().iter_mut().skip(at as usize);
        let bytes_of = words.iter().flat_map(|word| word.to_le_bytes());
        slot.zip(bytes_of).for_each(|(to, from)| *to = from);
        (self.words.buffer, at, bytes.max(4))
    }

    /// A new set of `layout`; `None` when the pool has no room left before the next settle.
    pub fn set(&mut self, layout: vk::DescriptorSetLayout) -> Option<vk::DescriptorSet> {
        let layouts = [layout];
        let info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.pool)
            .set_layouts(&layouts);
        // SAFETY: the pool and the layout are live.
        let sets = unsafe { self.context.device.allocate_descriptor_sets(&info) };
        self.sets += 1;
        sets.ok().and_then(|it| it.first().copied())
    }

    /// Frees every set and slot: the device has finished the dispatches that used them.
    pub fn reset(&mut self) -> Result<(), Error> {
        self.kept.clear();
        if self.sets == 0 {
            return Ok(());
        }
        (self.scratch_used, self.words_used, self.sets) = (0, 0, 0);
        let flags = vk::DescriptorPoolResetFlags::empty();
        // SAFETY: the settle that calls this waited for every dispatch using the pool's sets.
        unsafe { self.context.device.reset_descriptor_pool(self.pool, flags) }
            .map_err(|error| vk_error("descriptor-pool reset", error))
    }
}

impl Drop for LaneParts {
    fn drop(&mut self) {
        // SAFETY: the pool is owned here; the runner settles (or has failed) before it drops.
        unsafe { self.context.device.destroy_descriptor_pool(self.pool, None) };
    }
}

#[cfg(test)]
#[path = "tests/wave_lane_parts.rs"]
mod tests;
