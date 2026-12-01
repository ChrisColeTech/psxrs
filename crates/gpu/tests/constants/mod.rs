//! The constants that the device layer in `tests/services` reads, which gpu keeps to itself.

#[path = "../../src/constants/tiling.rs"]
pub mod tiling;

pub const PHYSICAL_DEVICE_INDEX: usize = 1;
pub const ENTRY_POINT: &std::ffi::CStr = c"main";
pub const APPLICATION_NAME: &std::ffi::CStr = c"psxrs";
pub const SPIRV_MAGIC: u32 = 0x0723_0203;
pub const TEXTURE_CACHE_BYTES: u64 = 2 << 30;
pub const KEPT_PIPELINES: usize = 1024;
