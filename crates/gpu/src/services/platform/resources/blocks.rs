//! Device-local memory for the device's copies of kept vertex streams (BATCH.md, W-BATCH (c)):
//! blocks of one buffer and one allocation each, cut into pieces. A piece holds its block, and
//! gives its range back when it is dropped, so a block goes only when no piece of it is held.
//! One allocation for each stream would pass the device's limit on allocations.

use std::sync::{Arc, Mutex, PoisonError};

use ash::vk;

use super::free_ranges::FreeRanges;
use crate::constants::STREAM_BLOCK_BYTES;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

/// What a block is used as: vertex streams and kept storage buffers, copied in and, for
/// tests, out.
const BLOCK_USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::VERTEX_BUFFER.as_raw()
        | vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
        | vk::BufferUsageFlags::TRANSFER_DST.as_raw()
        | vk::BufferUsageFlags::TRANSFER_SRC.as_raw(),
);
/// The least each piece is aligned to.
const LEAST_ALIGNMENT: u64 = 16;

pub(in crate::services::platform) struct Block {
    context: Arc<Context>,
    pub buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    pub size: u64,
    /// The memory type it was allocated from.
    pub memory_type: u32,
    free: Mutex<FreeRanges>,
}

impl std::fmt::Debug for Block {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (size, memory_type) = (self.size, self.memory_type);
        write!(
            formatter,
            "a block of {size} bytes in memory type {memory_type}"
        )
    }
}

impl Block {
    fn create(context: &Arc<Context>, size: u64) -> Result<Self, Error> {
        let device = &context.device;
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(BLOCK_USAGE)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: info has no pointers; the buffer is released below or in Drop.
        let buffer = unsafe { device.create_buffer(&info, None) }
            .map_err(|error| vk_error("stream block creation", error))?;
        let mut created = Self {
            context: Arc::clone(context),
            buffer,
            memory: vk::DeviceMemory::null(),
            size,
            memory_type: 0,
            free: Mutex::new(FreeRanges::new(size)),
        };
        // SAFETY: the buffer was just created on this device.
        let requirements = unsafe { device.get_buffer_memory_requirements(buffer) };
        let local = vk::MemoryPropertyFlags::DEVICE_LOCAL;
        created.memory_type = context.memory_type(requirements, local)?;
        let allocation = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(created.memory_type);
        // SAFETY: the memory type was chosen from this buffer's requirements.
        created.memory = unsafe { device.allocate_memory(&allocation, None) }
            .map_err(|error| vk_error("stream block allocation", error))?;
        // SAFETY: the memory satisfies the requirements; offset zero is aligned.
        unsafe { device.bind_buffer_memory(buffer, created.memory, 0) }
            .map_err(|error| vk_error("stream block binding", error))?;
        Ok(created)
    }

    fn ranges(&self) -> std::sync::MutexGuard<'_, FreeRanges> {
        self.free.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether no piece of it is taken.
    pub fn is_empty(&self) -> bool {
        self.ranges().is_empty()
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: the handles are owned here. No piece holds the block any more, and a piece is
        // dropped only after every batch that bound it has finished.
        unsafe {
            self.context.device.destroy_buffer(self.buffer, None);
            self.context.device.free_memory(self.memory, None);
        }
    }
}

/// A range of a block: where it starts, and the room it takes.
pub(in crate::services::platform) struct Piece {
    pub block: Arc<Block>,
    pub offset: u64,
    pub room: u64,
}

impl Drop for Piece {
    fn drop(&mut self) {
        self.block.ranges().give(self.offset, self.room);
    }
}

pub(in crate::services::platform) struct Blocks {
    blocks: Vec<Arc<Block>>,
    alignment: u64,
    context: Arc<Context>,
}

impl Blocks {
    pub fn create(context: &Arc<Context>) -> Self {
        let limits = &context.properties.limits;
        let storage = limits.min_storage_buffer_offset_alignment;
        Self {
            blocks: Vec::new(),
            alignment: storage.max(LEAST_ALIGNMENT),
            context: Arc::clone(context),
        }
    }

    /// A piece for `length` bytes, from the first block it fits in, or from a new block: one
    /// of `STREAM_BLOCK_BYTES`, or of its own size when it is larger.
    pub fn take(&mut self, length: u64) -> Result<Piece, Error> {
        let room = length.max(1).next_multiple_of(self.alignment);
        let piece = |block: &Arc<Block>, offset| Piece {
            block: Arc::clone(block),
            offset,
            room,
        };
        for block in &self.blocks {
            if let Some(offset) = block.ranges().take(room) {
                return Ok(piece(block, offset));
            }
        }
        let block = Arc::new(Block::create(&self.context, room.max(STREAM_BLOCK_BYTES))?);
        let offset = block.ranges().take(room).ok_or_else(|| {
            Error::Driver(format!("a new stream block has no room for {room} bytes"))
        })?;
        self.blocks.push(Arc::clone(&block));
        Ok(piece(&block, offset))
    }

    /// Frees the blocks that no piece holds. One an upload still writes lives until the
    /// device has finished with it (`render/stream_uploads.rs`).
    pub fn trim(&mut self) {
        self.blocks.retain(|block| !block.is_empty());
    }

    /// The blocks it holds.
    #[cfg(test)]
    pub fn blocks(&self) -> &[Arc<Block>] {
        &self.blocks
    }
}
