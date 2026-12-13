//! Host-side bounded preparation storage, not console format limits.
pub const PREPARE_SCRATCH_BYTES: usize = 1 << 20;
pub const DESCRIPTOR_SPAN_BYTES: usize = 64 << 10;
/// A kept program's bytes from which one write-watch look replaces reading them again: the
/// docs/09 §6.2 sweep (`build/.../tests/watch_sweep.rs`, X9-PREPARE.md S7d-2) measured a look
/// at 0.29 µs and a read and compare at 0.14 µs for 256 B and 0.76 µs for 512 B.
pub const PROGRAM_WATCH_BYTES: u64 = 512;
pub const READ_PLAN_RANGE: &str = "descriptor read plan field outside its resolved words";

/// Opt-in source miss evidence, bounded per renderer map.
pub const SOURCE_MISS_ENV: &str = "PSXRS_DIAG_SOURCE_MISS";
pub const DRAW_LRU_ENV: &str = "PSXRS_DRAW_LRU";
pub const DRAW_REPLAY_ENV: &str = "PSXRS_DIAG_DRAW_REPLAY";
pub const SOURCE_BUCKET_MS: u64 = 250;
pub const SOURCE_BUCKETS: usize = 4096;
pub const SOURCE_RECENT: usize = 64;
