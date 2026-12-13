//! Host scheduling policy; not guest hardware limits.
/// Draw batches owned at once: the one recording and those in flight (docs/waves/W3.md §3).
/// Each holds at least one draw-data chunk (`DRAW_CHUNK_BYTES`).
pub const SLOTS: usize = 6;
pub const MAX_DRAW_BYTES: u64 = SLOTS as u64 * (super::FULL_DRAW_BYTES + super::BATCH_BYTES);
/// The most command buffers sent and not waited for at once before the oldest is waited for
/// (`render/unwaited.rs`).
pub const UNWAITED: usize = 8;
pub const DEFERRED_LIMIT: usize = 128;
/// The most extra imports the wave model keeps over grid boundaries (`wave_memory_straddle.rs`)
/// before it frees them all; each holds one lane range's pages (First Light's is 1 MiB).
pub const LANE_STRADDLES: usize = 64;
/// Per stream and event class; cumulative counts continue after the detail cap.
pub const CROSSING_DETAILS: u64 = 64;
/// The largest read-only buffer a draw copies instead of binding it in place, on a device with
/// memory of its own (`HostSpans::copies`): in place, every read of it crosses the bus. 64 KiB
/// covers every constant buffer (the GCN limit is 64 KiB); measured on First Light's title,
/// device time about 21 to 12 ms a frame (docs/waves/FLWIN.md R2.4).
pub const COPIED_BUFFER_MOST: u64 = 64 * 1024;
pub const FAILED: &str = "an earlier submission failed";
pub const BUSY: &str = "completion slot is still pending";
pub const LOCK: &str = "completion ownership lock is poisoned";
pub const SERIAL: &str = "completion serial exhausted or invalid";
pub const DEFERRED: &str = "deferred end-of-pipe ownership is poisoned";
pub const DRAW_LIMIT: &str = "draw memory exceeds the completion slot bound";
pub const EOP_CONTROL: &str = "invalid end-of-pipe control";
pub const FATAL: &str = "fatal: GPU completion uncertain; retaining submitted owners until exit";
pub const FATAL_EXIT: i32 = 1;
