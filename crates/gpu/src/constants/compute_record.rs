//! A compute dispatch's record (`formats/compute_record.rs`, `renderer/compute_record.rs`,
//! docs/waves/W2c.md §3).

/// A record's first bytes, and the layout it has.
pub const RECORD_MAGIC: &[u8; 8] = b"PSXRSCR1";
/// The environment variable naming the folder records are written to.
pub const RECORD_FOLDER: &str = "PSXRS_DIAG_COMPUTE_RECORD";
/// A record's file extension.
pub const RECORD_EXTENSION: &str = "rec";
/// The dispatches of a program that are recorded, by their count: each replaces the last.
pub const RECORDED_DISPATCHES: [u32; 4] = [1, 16, 256, 4096];
/// Guest memory is recorded in whole pages of this many bytes (the write watch's pages).
pub const RECORD_PAGE_BYTES: u64 = 0x4000;
/// The most bytes one descriptor's range adds to a record; past it the range is cut, and a
/// load there reads what an unrecorded page holds in a comparison (nothing: 0).
pub const RECORD_RANGE_LIMIT: u64 = 256 << 20;
