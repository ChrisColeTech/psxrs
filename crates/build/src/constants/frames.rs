//! `PSXRS_LIFT_FRAMES`: one row per counted guest flip (`cli/lift_run/frame_rows.rs`).

/// The switch: the CSV file the rows are written to (`PSXRS_LIFT_FRAMES=<path>`).
pub const ENV: &str = "PSXRS_LIFT_FRAMES";
/// The file's first line names the wall-clock time of `end_ms` 0, in Unix milliseconds, so a
/// harness can align rows with its own clock; the second, the columns of every row.
pub const START: &str = "#start_unix_ms=";
pub const HEADER: &str = "#end_ms,interval_ms,flip_ms,submits,submit_ms,reads_ms,programs_ms,\
                          pipelines_ms,batches_ms,batch_waits_ms,waits_ms,modules,pipelines\n";
