//! Host retention policy and names for immutable Vulkan objects.
pub const SAMPLERS: usize = 1024;
pub const VIEWS_PER_IMAGE: usize = 32;
/// The guest bytes the wave model's texel cache keeps, to compare a dispatch's sampled image
/// with the last read of its T# (`renderer/wave_texels.rs`); and the device's kept sampled
/// images, by count (`render/stored_surfaces.rs`).
pub const KEPT_WAVE_TEXEL_BYTES: usize = 512 << 20;
pub const KEPT_WAVE_SAMPLED: usize = 64;
pub const SAMPLER_CREATE: &str = "cached sampler creation";
pub const VIEW_CREATE: &str = "cached image-view creation";
pub const VIEW_LOCK: &str = "image view cache lock poisoned";
pub const TRANSFER_VIEW: &str = "a transfer-only image cannot have a sampled view";
pub const COMPUTE_TEXEL_CHECK_ENV: &str = "PSXRS_DIAG_COMPUTE_TEXEL_CHECK";
pub const TEXEL_WATCH_DISAGREEMENT: &str = "compute texel write-watch disagreement";
pub const COMPUTE_TEXEL_AB_ENV: &str = "PSXRS_DIAG_COMPUTE_TEXEL_AB";
pub const COMPUTE_TEXEL_AB_SECONDS: u64 = 10;
