//! A developer's draw trace, single-draw bisect, and batch-sync switch
//! (`services/renderer/draw_trace.rs`).

/// Every draw's programs and the leading words of their user data are printed, numbered, on
/// the recorder's thread as the draw is recorded.
pub const DRAW_TRACE_ENV: &str = "PSXRS_DIAG_DRAW_TRACE";
/// Every draw is submitted and waited for alone, so the trace's last number is the draw a
/// device hang is in.
pub const DRAW_ALONE_ENV: &str = "PSXRS_DIAG_DRAW_ALONE";
/// A batch that fills inside a command buffer is submitted and waited for, not sent ahead, so
/// no submission runs while the next records.
pub const BATCH_SYNC_ENV: &str = "PSXRS_DIAG_BATCH_SYNC";
/// The most draws one batch records (`docs/waves/M7.md` §23): a developer's bisect of a
/// command-buffer hang.
pub const BATCH_DRAWS_ENV: &str = "PSXRS_DIAG_BATCH_DRAWS";
/// A developer's bisect: a draw that samples its own read-only depth target is refused by name
/// (with `PSXRS_X6_DRAW_SURVEY` it is left out), to test whether that aliasing is a hang's cause.
pub const REFUSE_OWN_DEPTH_ENV: &str = "PSXRS_DIAG_REFUSE_OWN_DEPTH";
/// A developer's bisect: draws whose vertex program's hash is one of these (comma-separated
/// hex) are refused by name, and left out under `PSXRS_X6_DRAW_SURVEY`.
pub const SKIP_VERTEX_ENV: &str = "PSXRS_DIAG_SKIP_VERTEX";
/// The same for a draw's pixel program's hash.
pub const SKIP_PIXEL_ENV: &str = "PSXRS_DIAG_SKIP_PIXEL";
/// A developer's bisect: every render target a draw samples is sampled from a copy, not from
/// the target's own image.
pub const COPY_TARGETS_ENV: &str = "PSXRS_DIAG_COPY_TARGETS";
/// A developer's bisect: frames are filled and counted but not blitted to the window.
pub const NO_PRESENT_ENV: &str = "PSXRS_DIAG_NO_PRESENT";
/// The leading user-data words a stage's trace prints.
pub const DRAW_TRACE_WORDS: usize = 6;
/// The leading dwords of each copied buffer a trace prints: where a count or loop bound lives.
pub const DRAW_TRACE_STORAGE_WORDS: usize = 12;
