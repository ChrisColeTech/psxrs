//! The device renderer: a draw's registers and guest memory become one draw on the device
//! (targets, pipeline, vertex data and descriptor sets). Unbuilt state is refused by name.
mod attributes;
mod bindings;
mod binds;
mod bound;
mod bound_buffer;
mod bound_texture;
mod color_order;
mod color_specs;
mod compute;
mod compute_codes;
mod compute_dump;
mod compute_lane;
pub(crate) mod compute_lane_cut;
mod compute_lane_for;
pub(crate) mod compute_lane_images;
mod compute_lane_labels;
pub(crate) mod compute_lane_run;
mod compute_lane_times;
mod compute_record;
mod compute_record_device;
mod compute_state;
mod compute_store_orders;
pub(crate) mod compute_wave;
pub(crate) mod compute_wave_images;
mod compute_wave_writes;
mod degamma;
mod device;
mod dispatch_trace;
mod draw_log;
mod draw_looks;
mod draw_override;
mod draw_record;
mod draw_record_noting;
pub(crate) mod draw_replay;
#[path = "draw_trace.rs"]
pub(crate) mod draw_trace;
mod draw_words;
mod execution;
mod first_pass;
mod float_pairs;
mod formats;
mod gds_order;
pub(crate) mod gfx10;
mod index_window;
mod kept_budget;
mod kept_tables;
pub(crate) mod list_trace;
mod live_reads;
mod look_batch;
mod module_key;
mod modules;
mod null_image;
mod pictures;
mod pool;
mod quad_list;
mod read_plan;
mod recorder;
pub(crate) mod request;
mod request_reads;
mod samplers;
pub(crate) mod shader_dump;
mod sources;
mod stages;
mod stencil;
pub(crate) mod stencil_planes;
mod stream_trace;
mod targets;
mod texture_reads;
pub(crate) mod textures;
#[path = "trace_window.rs"]
pub(crate) mod trace_window;
mod vertex_range;
mod watch;
pub(crate) mod wave_texels;
pub(crate) mod wave_time;
mod wave_tsharps;
use super::executor::Renderer;
use crate::model::gfx10::surfaces::Rendered;
use crate::model::{Dispatch, Draw, Error, Registers};
use float_pairs::FloatPairs;
use gfx10::htile::Cleared;
use modules::Modules;
use std::sync::{Arc, Mutex};
pub(crate) struct DeviceRenderer {
    /// The device, on the recorder's thread (`recorder.rs`).
    recorder: recorder::Recorder,
    /// The PS4 programs' modules, and then the PS5's.
    modules: Modules,
    gfx10_modules: gfx10::modules::Modules,
    float_pairs: FloatPairs,
    /// The targets that PS5 draws have drawn into. A PS4 draw neither reads nor adds to them.
    rendered: Rendered,
    /// The PS5 depth surfaces with HTILE that a draw has cleared in full.
    cleared: Cleared,
    /// Whether the device has the property. Every module is told, the PS4's and the PS5's.
    preserves_special_floats: bool,
    /// The device rounds each float operation alone; every module is told (F1.md).
    rounds_each_operation: bool,
    /// The binding thread, which reads PS4 draws' memory into its pool of buffers and keeps
    /// the live-read ranges (`binds.rs`, `docs/waves/FLWIN-BIND.md`).
    binds: binds::Binds,
    /// PS5 draws' bindless tables as the device keeps them (`kept_tables.rs`).
    tables: kept_tables::KeptTables,
    /// The PS4's compute modules and the device's compute objects (`compute_state.rs`),
    /// shared with a dispatch made later on the binding threads (`compute_late.rs`).
    compute: Arc<Mutex<compute_state::DispatchState>>,
    /// The compute programs' numbers, found at each dispatch's packet (`compute_codes.rs`).
    codes: compute_codes::Codes,
    /// The watched guest qword diagnostic (`PSXRS_DIAG_WATCH`, `watch.rs`).
    watch: watch::Watch,
    /// A draw queued since the draws were last submitted binds the GDS (`gds_order.rs`).
    gds_draws: bool,
    /// What builds programs and pipelines ahead and keeps them across runs (`device.rs`).
    kept: device::Kept,
}
fn refuse<T>(what: impl Into<String>) -> Result<T, Error> {
    Err(Error::Unsupported(what.into()))
}

#[path = "compute_late.rs"]
mod compute_late;
#[path = "request_draw.rs"]
mod request_draw;
