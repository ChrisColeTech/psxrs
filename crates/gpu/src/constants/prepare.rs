//! Host-side bounded preparation storage, not console format limits.
pub const PREPARE_SCRATCH_BYTES: usize = 1 << 20;
pub const DESCRIPTOR_SPAN_BYTES: usize = 64 << 10;
pub const READ_PLAN_RANGE: &str = "descriptor read plan field outside its resolved words";
