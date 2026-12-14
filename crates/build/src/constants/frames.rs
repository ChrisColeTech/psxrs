//! `PSXRS_LIFT_FRAMES`: one row per counted guest flip (`cli/lift_run/frame_rows.rs`).

/// The switch: the CSV file the rows are written to (`PSXRS_LIFT_FRAMES=<path>`).
pub const ENV: &str = "PSXRS_LIFT_FRAMES";
/// Opt in alongside lift progress. Group times are nanoseconds from rate initialization.
pub const GROUP_CLOCK: &str = "PSXRS_DIAG_GROUP_CLOCK";
pub const GROUP_BEGIN: &str = "lift progress group begin:";
pub const GROUP_END: &str = "lift progress group end:";
/// The file's first line names the wall-clock time of `end_ms` 0, in Unix milliseconds, so a
/// harness can align rows with its own clock; the second, the columns of every row.
pub const START: &str = "#start_unix_ms=";
/// After the counts, each kind of draw read (`gpu::READ_KINDS`): its ms and bytes, and the
/// watch's looks in ms only (a look reads no bytes).
pub const HEADER: &str = "#end_ms,interval_ms,flip_ms,submits,submit_ms,reads_ms,programs_ms,\
                          pipelines_ms,batches_ms,batch_waits_ms,waits_ms,modules,pipelines,\
                          read_textures_ms,read_textures_bytes,read_streams_ms,\
                          read_streams_bytes,read_indices_ms,read_indices_bytes,\
                          read_buffers_ms,read_buffers_bytes,read_descriptors_ms,\
                          read_descriptors_bytes,read_programs_ms,read_programs_bytes,\
                          read_looks_ms\n";
