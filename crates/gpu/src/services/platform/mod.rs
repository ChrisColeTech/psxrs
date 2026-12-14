mod compute;
mod compute_buffers;
mod compute_images;
mod compute_objects;
mod context;
mod context_memory;
mod depth_clamp;
mod device;
mod device_extensions;
mod device_fault;
mod device_features;
mod device_name;
mod device_order;
mod dispatch;
mod driver_settings;
mod extras;
mod gds;
mod gpu_pstate;
mod graphics;
mod group_memory;
mod guest_import_calls;
mod guest_imports;
mod guest_map_buffer;
mod host_spans;
mod in_flight;
mod lane_entry;
mod lent_memory;
mod loader;
mod mesh;
mod patched_driver;
mod pipeline;
mod pipeline_cache;
mod present;
mod present_support;
pub(super) mod producer_trace;
mod queue;
#[path = "wave_release.rs"]
pub(crate) mod release;
mod render;
mod resources;
mod state;
mod subgroups;
mod table_limits;
mod vulkan;
mod wave_bank;
mod wave_crossings;
mod wave_flight;
mod wave_memory;
mod wave_order;
mod wave_program_times;
mod wave_retire_causes;
mod wave_run;
mod wave_status;
mod wave_stream;
mod wave_swap;
mod wave_table;
mod wave_views;

pub(crate) use compute::{Binding, Compute, Kind};
pub(crate) use compute_buffers::run as run_compute_buffers;
pub(crate) use compute_images::ImageArray;
pub(crate) use context::Context;
pub use gpu_pstate::gpu_pstate_line;
pub use graphics::execute_copy;
pub(crate) use guest_imports::GuestImports;
pub(crate) use host_spans::{HostSpan, HostSpans};
pub(crate) use in_flight::dispatching;
pub use lane_entry::{LaneBound, execute_lane};
pub(crate) use lent_memory::{Lender, drained};
pub(crate) use present::Presenter;
pub(crate) use render::{
    DispatchImage, DispatchRun, KeptIndex, KeptTexture, PipelineBank, RenderDevice, TableImage,
    TableImageIndex,
};
pub use vulkan::{execute_compute, execute_wave};
pub(crate) use wave_bank::WaveBank;
pub(crate) use wave_flight::WaveFlight;
pub(crate) use wave_retire_causes::{because, because_packet};
pub(crate) use wave_run::{LaneDispatch, LaneRan, LaneRange, WaveDispatch, WaveImages, WaveRunner};

// The tests' own guest memory.
#[cfg(test)]
mod owned_words;

#[cfg(all(test, windows))]
#[path = "tests/release_permission.rs"]
mod release_permission;

#[cfg(test)]
#[path = "render/tests/lane_stencil.rs"]
mod lane_stencil;

#[cfg(test)]
#[path = "render/tests/lane_image_defer.rs"]
mod lane_image_defer;

#[cfg(test)]
#[path = "render/tests/compute_target_parts.rs"]
mod compute_target_parts;
