//! Host retention policy and names for immutable Vulkan objects.
pub const SAMPLERS: usize = 1024;
pub const VIEWS_PER_IMAGE: usize = 32;
pub const SAMPLER_CREATE: &str = "cached sampler creation";
pub const VIEW_CREATE: &str = "cached image-view creation";
pub const VIEW_LOCK: &str = "image view cache lock poisoned";
pub const TRANSFER_VIEW: &str = "a transfer-only image cannot have a sampled view";
