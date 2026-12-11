//! Host scheduling policy; not guest hardware limits.
/// Draw batches owned at once: the one recording and those in flight (docs/waves/W3.md §3).
/// Each holds at least one draw-data chunk (`DRAW_CHUNK_BYTES`).
pub const SLOTS: usize = 6;
pub const MAX_DRAW_BYTES: u64 = SLOTS as u64 * (super::FULL_DRAW_BYTES + super::BATCH_BYTES);
/// The most command buffers sent and not waited for at once before the oldest is waited for
/// (`render/unwaited.rs`).
pub const UNWAITED: usize = 8;
pub const DEFERRED_LIMIT: usize = 128;
pub const FAILED: &str = "an earlier submission failed";
pub const BUSY: &str = "completion slot is still pending";
pub const LOCK: &str = "completion ownership lock is poisoned";
pub const SERIAL: &str = "completion serial exhausted or invalid";
pub const DEFERRED: &str = "deferred end-of-pipe ownership is poisoned";
pub const DRAW_LIMIT: &str = "draw memory exceeds the completion slot bound";
pub const EOP_CONTROL: &str = "invalid end-of-pipe control";
pub const FATAL: &str = "fatal: GPU completion uncertain; retaining submitted owners until exit";
pub const FATAL_EXIT: i32 = 1;
