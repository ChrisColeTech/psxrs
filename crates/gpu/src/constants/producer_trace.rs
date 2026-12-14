//! Diagnostic selection from the Windows loss logs (FL60-PRODUCERS), not device limits.

pub const ENV: &str = "PSXRS_DIAG_PRODUCERS";
pub const PRODUCER: u64 = 0x929b8015;
pub const CONSUMER: u64 = 0xd7fe6238;
pub const PRODUCERS: usize = 68;
pub const CONSUMERS: usize = 4;
pub const DISPATCHES: usize = PRODUCERS + CONSUMERS;
/// Same per-dispatch ceiling as lane coverage; reject overflow rather than clipping.
pub const BINDINGS: usize = 12;
