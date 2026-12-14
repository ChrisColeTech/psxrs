//! The constants that the device layer in `tests/services` reads, which gpu keeps to itself.

#[path = "../../src/constants/cache.rs"]
pub mod cache;
#[path = "../../src/constants/descriptors.rs"]
pub mod descriptors;
#[path = "../../src/constants/dispatch_cost.rs"]
pub mod dispatch_cost;
#[path = "../../src/constants/draw_trace.rs"]
pub mod draw_trace;
#[path = "../../src/constants/gfx10_draw.rs"]
pub mod gfx10_draw;
#[path = "../../src/constants/objects.rs"]
pub mod objects;
#[path = "../../src/constants/opcodes.rs"]
pub mod opcodes;
#[path = "../../src/constants/overlap.rs"]
pub mod overlap;
#[path = "../../src/constants/present.rs"]
pub mod present;
#[path = "../../src/constants/tiling.rs"]
pub mod tiling;
#[path = "../../src/constants/timestamps.rs"]
pub mod timestamps;

pub const PHYSICAL_DEVICE_INDEX: usize = 1;
pub const GPU_BUS_ENV: &str = "PSXRS_GPU_BUS";
pub const DEFAULT_GPU_BUS: u32 = 0x04;
pub const ENTRY_POINT: &std::ffi::CStr = c"main";
pub const APPLICATION_NAME: &std::ffi::CStr = c"psxrs";
pub const SPIRV_MAGIC: u32 = 0x0723_0203;
pub const TEXTURE_CACHE_BYTES: u64 = 2 << 30;
pub const TEXTURE_UPLOAD_CHUNK_BYTES: usize = 256 << 20;
pub const TABLE_TEXTURE_BYTES_PER_SECOND: u64 = 160 << 20;
pub const TABLE_TEXTURE_BURST_BYTES: u64 = 32 << 20;
pub const IMAGE_BLOCK_BYTES: u64 = 256 << 20;
pub const STREAM_CACHE_BYTES: usize = 1 << 30;
pub const STREAM_BLOCK_BYTES: u64 = 64 << 20;
pub const STREAM_STAGING_BYTES: u64 = 4 << 20;
pub const STREAM_UPLOAD_SETS: usize = 8;
pub const STREAM_PRUNE_LEAST: usize = 256;
pub const MEASURED_PLACES: usize = 1 << 15;
pub const MEASURED_WRITES: usize = 1 << 14;
pub const MEASURED_PROGRAMS: usize = 1024;
pub const BATCH_DRAWS: usize = 128;
pub const BATCH_SAMPLERS: usize = 1024;
pub const BATCH_IMAGES: usize = 256;
pub const BATCH_BYTES: u64 = 256 << 20;
pub const KEPT_PART_BYTES: u64 = 256 << 20;
pub const DRAW_CHUNK_BYTES: u64 = 32 << 20;
pub const KEPT_DRAW_BYTES: u64 = BATCH_BYTES + DRAW_CHUNK_BYTES;
pub const FULL_DRAW_BYTES: u64 = KEPT_DRAW_BYTES - DRAW_CHUNK_BYTES;
pub const GDS_BYTES: u64 = 64 * 1024;
