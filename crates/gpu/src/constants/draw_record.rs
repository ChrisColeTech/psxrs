//! A draw's record (`formats/draw_record.rs`, `renderer/draw_record.rs`,
//! docs/waves/DEV5-FL.md).

/// A record's first bytes, and the layout it has.
pub const DRAW_RECORD_MAGIC: &[u8; 8] = b"PSXRSDR1";
/// The environment variable naming the folder records are written to (with the draw trace's
/// names: a request keeps its programs' hashes while either is set).
pub use super::draw_trace::DRAW_RECORD_FOLDER;
/// The pixel program whose draws are recorded: its hash in hex, as the draw trace prints it.
pub const DRAW_RECORD_PIXEL: &str = "PSXRS_DIAG_DRAW_RECORD_PIXEL";
/// `<seconds>:<draws>`: that many consecutive draws of the program are recorded
/// (`<hash>-<n>.drec`, `n` from 0), and again each time that many seconds have passed, each
/// group replacing the last, so a run stopped in a scene keeps that scene's draws. Zero
/// seconds records one group; `0:1` when unset.
pub const DRAW_RECORD_EVERY: &str = "PSXRS_DIAG_DRAW_RECORD_EVERY";
/// A record's file extension.
pub const DRAW_RECORD_EXTENSION: &str = "drec";
