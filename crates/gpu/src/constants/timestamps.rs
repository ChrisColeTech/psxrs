//! Timestamp query pools (`services/platform/resources/timestamp_pools.rs`).

/// How many pairs of timestamp queries one query pool holds. 1: each `Commands` has a pool
/// of two queries to itself. On macOS 64: MoltenVK backs a timestamp pool with one
/// `MTLCounterSampleBuffer`, of which the device makes only so many, so one pool serves many
/// `Commands` (docs/waves/FAULT-FL.md, fault 3).
#[cfg(not(target_os = "macos"))]
pub const PAIRS: u32 = 1;
#[cfg(target_os = "macos")]
pub const PAIRS: u32 = 64;
