//! Sanity limits checked before anything is allocated (the pkg-to-anyps5 safety rules, docs/02 section 2.10:
//! sizes from headers are checked before anything is allocated; every inconsistency is an error).

/// A package's entry-table entry count must stay under this; real packages hold tens of entries.
pub const MAX_ENTRY_COUNT: u32 = 10_000;

/// An entry-table entry is 0x20 bytes; the table itself must start inside the file.
pub const ENTRY_SIZE_BYTES: u32 = 0x20;

/// A single entry's declared size must stay under this; real packages stay far below it.
pub const MAX_ENTRY_SIZE_BYTES: u64 = 256 * 1024 * 1024 * 1024;
