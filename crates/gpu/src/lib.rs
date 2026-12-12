mod constants;
pub mod formats;
pub mod model;
mod services;
pub use services::pacing::{HOST_FPS, Pacer};

// Shared device fixtures also compile as integration tests, where this name is external.
#[cfg(test)]
extern crate self as gpu;

pub use model::{
    CopyReport, CopyRequest, DisplayFormat, Draw, Error, ExecutionReport, Indices, Registers,
    SurfaceShape,
};
pub use services::{
    BatchTimes, CommandJob, CommandThread, Completion, Done, DrawBuffers, DrawReplay, DrawRun,
    Executor, Flush, FrameParts, Gfx10Counts, Gfx10Queue, Gfx10Spent, Gfx10Textures, Gfx10Times,
    Host, HostImports, HostOptions, HostSource, LaneBound, NewTargets, READ_KINDS, Renderer,
    StreamCopies, WatchChecks, execute_compute, execute_copy, execute_draw_record, execute_lane,
    execute_wave, frame_parts, gpu_gaps_line, gpu_pstate_line, present_split_line, programs,
    start_measuring, take_batch_times, take_draw_buffers, take_flushes, take_gfx10_textures,
    take_gfx10_times, take_host_imports, take_measures, take_new_targets, take_phases,
    take_stream_copies, wait_line, watch_check_lines,
};
