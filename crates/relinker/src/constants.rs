//! Native rewrite sizes and architecture limits.

/// Size of an x86-64 near relative jump.
pub const NEAR_JUMP_BYTES: usize = 5;
/// System V x86-64 red-zone size.
pub const RED_ZONE_BYTES: u32 = 128;
/// Maximum x86-64 instruction length.
pub const MAX_INSTRUCTION_BYTES: usize = 15;
