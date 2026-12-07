//! Device memory for textures' images, cut from large blocks (lead, 2026-12-06): GTA VI's kept
//! table made 13,000 to 18,000 images, each with an allocation of its own (o11, o12), past the
//! least limit Vulkan allows (`maxMemoryAllocationCount`, 4,096) and slow to make. A block is one
//! allocation of `IMAGE_BLOCK_BYTES` in one memory type; a piece of it is bound to one image and
//! gives its range back when the image goes, and a block nothing holds is freed when a new one
//! is made. An image larger than a quarter of a block has an allocation of its own. Blocks hold
//! only images in the optimal tiling, so `bufferImageGranularity` never applies between pieces.

use std::sync::{Arc, Mutex, PoisonError};

use ash::vk;

use super::free_ranges::FreeRanges;
use crate::constants::IMAGE_BLOCK_BYTES;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

pub(in crate::services::platform) struct MemoryBlock {
    context: Arc<Context>,
    pub memory: vk::DeviceMemory,
    memory_type: u32,
    free: Mutex<FreeRanges>,
}

impl Drop for MemoryBlock {
    fn drop(&mut self) {
        // SAFETY: owned here; no piece holds the block, and a piece goes only with its image,
        // after every use of the image has finished.
        unsafe { self.context.device.free_memory(self.memory, None) };
    }
}

/// A range of a block, bound to one image.
pub(in crate::services::platform) struct MemoryPiece {
    pub block: Arc<MemoryBlock>,
    pub offset: u64,
    room: u64,
}

impl Drop for MemoryPiece {
    fn drop(&mut self) {
        let mut free = self
            .block
            .free
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        free.give(self.offset, self.room);
    }
}

#[derive(Default)]
pub(in crate::services::platform) struct ImageBlocks(Mutex<Vec<Arc<MemoryBlock>>>);

impl ImageBlocks {
    /// A piece for an image with these requirements, in memory of `memory_type`; `None` for an
    /// image too large to share a block.
    pub fn take(
        &self,
        context: &Arc<Context>,
        requirements: vk::MemoryRequirements,
        memory_type: u32,
    ) -> Result<Option<MemoryPiece>, Error> {
        let (room, alignment) = (requirements.size, requirements.alignment.max(1));
        if room > IMAGE_BLOCK_BYTES / 4 || !alignment.is_power_of_two() {
            return Ok(None);
        }
        let mut blocks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let piece = |block: &Arc<MemoryBlock>| {
            let mut free = block.free.lock().unwrap_or_else(PoisonError::into_inner);
            let offset = free.take_aligned(room, alignment)?;
            Some(MemoryPiece {
                block: Arc::clone(block),
                offset,
                room,
            })
        };
        let mut usable = blocks.iter().filter(|it| it.memory_type == memory_type);
        if let Some(found) = usable.find_map(piece) {
            return Ok(Some(found));
        }
        blocks.retain(|it| Arc::strong_count(it) > 1);
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(IMAGE_BLOCK_BYTES)
            .memory_type_index(memory_type);
        // SAFETY: the memory type is one the image's requirements allow.
        let memory = unsafe { context.device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("image block allocation", error))?;
        let block = Arc::new(MemoryBlock {
            context: Arc::clone(context),
            memory,
            memory_type,
            free: Mutex::new(FreeRanges::new(IMAGE_BLOCK_BYTES)),
        });
        let found = piece(&block);
        blocks.push(block);
        Ok(found)
    }
}
