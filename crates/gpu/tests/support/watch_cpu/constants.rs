//! Private GPU constants needed by the CPU source fixture, as tests/constants does for Vulkan.
#[path = "../../../src/constants/gfx10_draw.rs"]
pub mod gfx10_draw;
#[path = "../../../src/constants/tiling.rs"]
pub mod tiling;
pub const TEXTURE_BLOCK_BYTES: usize = 256 << 10;
pub const WATCH_CHECK_ENV: &str = "PSXRS_WATCH_CHECK";
pub const HOST: &str = "gpu";
