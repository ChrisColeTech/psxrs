//! Host allocation policy, not console limits.
pub const SETS: u32 = 256;
pub const PER_KIND: u32 = 8192;
pub const RETAINED: usize = 2;
pub const OVERFLOW: &str = "descriptor requirements overflow";
pub const KIND: &str = "unsupported descriptor arena type";
pub const BUSY: &str = "descriptor arena still has live sets or pending commands";
pub const POISONED: &str = "descriptor arena is poisoned";
pub const LAYOUTS: &str = "descriptor layout count differs from requirements";
pub const ALLOCATED: &str = "descriptor allocation returned an unexpected set count";
pub const QUARANTINED: &str = "renderer resources quarantined after uncertain completion";
pub const CREATE: &str = "descriptor arena pool creation";
pub const ALLOCATE: &str = "descriptor arena set allocation";
pub const RESET: &str = "descriptor arena pool reset";
pub const DISCARD: &str = "render command-buffer discard";
