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
/// A developer's look at a frame: `<folder>:<first>:<last>` writes the targets each pass among
/// those draws drew into and sampled (`platform/render/pass_dump.rs`).
pub const PASS_DUMP_ENV: &str = "PSXRS_DIAG_PASS_DUMP";
/// With the pass dump: every draw in its range is written, not only a change of targets.
pub const PASS_DUMP_EACH_ENV: &str = "PSXRS_DIAG_PASS_DUMP_EACH";
/// `<seconds>:<draws>`: the trace prints only that many draws, from that many seconds after
/// the first draw, and the pass dump's numbers count from there (`renderer/trace_window.rs`).
pub const TRACE_AT_ENV: &str = "PSXRS_DIAG_AT";
/// The folder a chosen pixel program's draws are recorded to (`constants/draw_record.rs`,
/// `renderer/draw_record.rs`); a draw's request keeps its programs' hashes while it is set.
pub const DRAW_RECORD_FOLDER: &str = "PSXRS_DIAG_DRAW_RECORD";
/// A developer's bisect: frames are filled and counted but not blitted to the window.
pub const NO_PRESENT_ENV: &str = "PSXRS_DIAG_NO_PRESENT";
/// A developer's check: each vertex stream a draw fetches past its V#'s records is printed
/// once per program, V# and index range (`stream_trace.rs`).
pub const STREAM_REACH_ENV: &str = "PSXRS_DIAG_STREAM_REACH";
/// A developer's bisect: `<hash>:<start>:<end>` draws one program's indices `[start, end)`
/// only (`index_window.rs`).
pub const INDEX_WINDOW_ENV: &str = "PSXRS_DIAG_INDEX";
/// A developer's bisect: `<hash>` draws that program with a one-pixel scissor.
pub const POINT_SCISSOR_ENV: &str = "PSXRS_DIAG_POINT_SCISSOR";
/// A developer's bisect: `<hash>[,<hash>]:<flag>[+<flag>]` changes the listed programs'
/// draws' cull, stencil and depth state (`draw_override.rs`).
pub const DRAW_OVERRIDE_ENV: &str = "PSXRS_DIAG_DRAW_OVERRIDE";
/// The leading user-data words a stage's trace prints: all sixteen, since a V# passed in user
/// data (its record count a loop's bound) can sit past the sixth (`docs/waves/M7.md` §26).
pub const DRAW_TRACE_WORDS: usize = 16;
/// The leading dwords of each copied buffer a trace prints: where a count or loop bound lives.
pub const DRAW_TRACE_STORAGE_WORDS: usize = 16;
/// First Light's tiled light lists, as a trace reads a copied buffer (`list_trace.rs`): the
/// number that ends a list, and the entries of one 16x16-pixel tile.
pub const LIST_END: u16 = 0xffff;
pub const LIST_TILE_ENTRIES: usize = 128;
