//! Device objects that release themselves: a mapped host buffer, an image with its view, and
//! a command buffer that runs one batch at a time. And the barriers between an image's uses.

mod barriers;
mod blocks;
mod buffer;
mod command_waiters;
mod commands;
mod completion;
mod fence_state;
mod format_features;
mod free_ranges;
mod image;
mod image_allocation;
mod image_blocks;
mod image_pool;
// The draw tests' copy of this module has no lane path to make one.
#[allow(dead_code)]
mod local_buffer;
#[cfg(test)]
mod memory_place;
mod memory_pool;
mod texels;
mod timestamp_pools;
mod timestamps;
mod uncertain;
mod view_cache;
mod view_key;

#[cfg(test)]
pub(super) use barriers::{RECORDED, Recorded};
pub(super) use barriers::{layers, range, transition};
pub(super) use blocks::{Block, Blocks, Piece};
pub(super) use buffer::HostBuffer;
pub(super) use command_waiters::waiting;
pub(super) use commands::{Commands, Step};
pub(super) use image::{Image, Parts};
pub(super) use image_blocks::ImageBlocks;
pub(crate) use image_pool::ImagePool;
#[allow(unused_imports)] // The draw tests' copy of this module has no lane path to use it.
pub(super) use local_buffer::LocalBuffer;
#[cfg(test)]
pub(super) use memory_place::{is_device_local, memory_place};
pub(crate) use memory_pool::MemoryPool;
pub(super) use texels::{four_byte_texels, read_back_bytes};
pub(crate) use timestamp_pools::TimestampPools;
pub(super) use view_cache::ImageView;
pub(super) use view_key::ViewKey;
