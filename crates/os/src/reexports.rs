//! The crate's public surface, re-exported at the crate root (`lib.rs`).

pub use crate::args::{
    Args, Callback, GuestCall, GuestCallResult, GuestThreadContext, Protections, ReturnValue, Value,
};
pub use crate::audio_out::{AudioHost, AudioSink, VOLUME_0DB, silent::*, usage::*};
pub use crate::av_player::{
    AudioBlock, MediaDecoder, MediaHost, MediaStream, MovieClock, OpenError, StreamKind,
    VideoFrame, host_decoders, register_av_player, register_av_player_with,
};
pub use crate::graphics_host::{
    CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, Surface, mapper, mapper::GuestMapper,
    sections, watch,
};
pub use crate::graphics_host::{GraphicsEvents, Presented};
pub use crate::host_data::{HostDataInit, HostDataSymbol, symbol as host_data_symbol};
pub use crate::host_data_table::SYMBOLS;
pub use crate::json2::register_json2;
pub use crate::mount::{FileSource, HostMount, Mount, Node};
pub use crate::mount_layers::{LayeredMount, MetadataMount};
pub use crate::mount_list::Listing;
pub use crate::mount_packages::PackageMount;
pub use crate::mount_store::{FileStore, HostStore, OpenMode, Store, StoreError};
pub use crate::ngs2::register_ngs2;
pub use crate::nid_names::ps4_name;
pub use crate::nid_names_ps5::{nid_name, ps5_rows};
pub use crate::pad::{
    PadAxes, PadButton, PadInput, PadOutput, PadSample, STICK_CENTRE, TOUCH_HEIGHT, TOUCH_WIDTH,
    register_pad,
};
pub use crate::ps5_agc::{AgcDisplay, AgcQueue, Tessellation, register_agc_submit, tessellation};
pub use crate::ps5_arguments::ProcessArguments;
pub use crate::ps5_hle::{ampr_use::*, register_ampr, register_process_arguments, register_ps5};
pub use crate::registry::*;
pub use crate::registry_error::RegistryError;
pub use crate::save_data::{SaveFolder, SpaceProbe, register_save_data, register_save_data_with};
#[cfg(target_os = "macos")]
pub use crate::services::gpu_fill::GpuFill;
pub use crate::startup::{GuestMemory, Process, Thread};
pub use crate::startup_app_param::register_app_parameters;
pub use crate::startup_audio_out::register_audio_out;
pub use crate::startup_files::register_files;
pub use crate::startup_flexible::register_flexible_memory;
pub use crate::startup_hle::{
    KernelServices, register_kernel, register_kernel_with, register_startup,
};
pub use crate::startup_modules::{ModuleRecord, register_modules};
pub use crate::startup_np_trophy::register_np_trophy;
pub use crate::startup_playgo::register_playgo;
pub use crate::startup_process_param::register_process_parameters;
pub use crate::startup_system_service::SYSTEM_LANGUAGE;
pub use crate::startup_thread_specific_finish::{RUNTIME_LIBRARY, THREAD_SPECIFIC_NEXT};
pub use crate::startup_videodec::register_videodec;
pub use crate::trace::{Backend, ImportTrace, TraceResult};
pub use crate::vfs::Vfs;
pub use crate::video_out::{VideoOut, register_video_out};
pub use crate::videodec::{
    Picture, VideoDecoder, VideoDecoderHost, in_display_order, videodec_host,
};
pub use crate::{
    gnm_events::GnmDriver, gnm_events::register_gnm_driver, gnm_submit::register_gnm_submit,
};
