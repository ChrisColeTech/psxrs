//! Registration of the PS5 forms: the families a PS5 title imports beyond the PS4 surface.
//! They are registered for every run (a PS4 title never imports their NIDs).

mod acm;
pub(crate) mod ajm;
mod ampr;
mod apr;
mod buffer_changes;
mod content_services;
mod content_space;
mod coredump;
mod data_system;
mod display_buffers;
mod flip_control;
mod font;
mod http2;
mod ime_dialog;
mod ime_keyboard;
mod kernel_internals;
mod named_memory;
mod np_auth;
mod np_entitlement;
mod np_game_intent;
mod np_trophy2;
mod np_web_api2;
mod pad_modes;
mod pad_triggers;
mod posix_semaphores;
pub(crate) mod posix_threads;
mod psml_mfsr2;
mod save_forms;
mod share;
mod shown_buffers;
mod temporary_data;
mod text_to_speech;
mod unwind_info;
mod video_out;
mod voice;

use crate::startup_sync::State;
use crate::{ModuleRecord, Registry, RegistryError};
/// What the AMPR engines did, for the host's progress line.
pub mod ampr_use {
    pub use super::ampr::amm_resident::partially_resident;
    pub use super::ampr::amm_time::AmmTime;
    pub use super::ampr::read_order::ReadOrder;
    pub use super::ampr::usage::{AprUse, Blocked, SlowRead, Waited};
}
pub(crate) use pad_modes::{REMOTE_CONTROLLER, VIBRATION_MODE};
pub(crate) use pad_triggers::{EFFECT_STATE, SET_EFFECT};

/// The families with no run-time input; called from `register_startup`.
pub(crate) fn register(registry: &mut Registry, sync: State) -> Result<(), RegistryError> {
    crate::ps5_agc::register(registry)?;
    crate::ps5_kernel_process::register(registry)?;
    crate::ps5_direct_memory::register(registry)?;
    crate::ps5_random::register(registry)?;
    crate::ps5_rtc::register(registry)?;
    crate::ps5_system_service::register(registry)?;
    crate::ps5_user_service::register(registry)?;
    data_system::register(registry)?;
    named_memory::register(registry)?;
    np_entitlement::register(registry)?;
    np_auth::register(registry)?;
    psml_mfsr2::register(registry)?;
    voice::register(registry)?;
    ime_dialog::register(registry)?;
    font::register(registry)?;
    coredump::register(registry)?;
    kernel_internals::register(registry)?;
    text_to_speech::register(registry)?;
    ajm::register(registry)?;
    acm::register(registry)?;
    np_web_api2::register(registry)?;
    http2::register(registry)?;
    ime_keyboard::register(registry)?;
    share::register(registry)?;
    content_services::register(registry)?;
    np_game_intent::register(registry)?;
    posix_semaphores::register(registry, &sync)?;
    video_out::register(registry)?;
    crate::ps5_sync_on_address::register(registry, sync)
}

/// The families that need the run's inputs: the module table, and the file family already
/// registered (the POSIX file names run the registered `sceKernel*` functions). Call last.
pub fn register_ps5(
    registry: &mut Registry,
    modules: Vec<ModuleRecord>,
) -> Result<(), RegistryError> {
    unwind_info::register(registry, &std::sync::Arc::new(modules.clone()))?;
    crate::ps5_kernel_process::register_thread_atexit(registry, modules)?;
    named_memory::register_flexible(registry)?;
    posix_threads::register(registry)?;
    save_forms::register(registry)?;
    crate::ps5_posix_files::register(registry)
}

/// AMPR (file ids, command buffers that read files and map AMM memory, their submission) over
/// the title's files, with guest memory and its mapper for the engines that run them; and the
/// title's temporary data over the same file tree (`/temp0`), and its trophies (read from its
/// trophy package there).
pub fn register_ampr(
    registry: &mut Registry,
    vfs: crate::Vfs,
    memory: std::sync::Arc<dyn crate::GuestAccess>,
    mapper: std::sync::Arc<dyn crate::GuestMapper>,
) -> Result<(), RegistryError> {
    temporary_data::register(registry, vfs.clone())?;
    np_trophy2::register(registry, vfs.clone())?;
    ampr::register(registry, vfs, (memory, mapper))
}

/// The PS5's forms on the VideoOut port: registering display buffers and changing their
/// attribute, flip pairing and the latency calls.
pub(crate) fn register_display_buffers(
    registry: &mut Registry,
    port: &crate::video_out_port::State,
) -> Result<(), RegistryError> {
    display_buffers::register(registry, port)?;
    buffer_changes::register(registry, port)?;
    flip_control::register(registry, port)
}

/// Shows slot `index` if it is a PS5 buffer. Answers false, with nothing done, if it is not.
pub(crate) fn present(
    port: &crate::video_out_port::Service,
    index: i32,
    surface: Option<crate::Surface>,
) -> Result<bool, RegistryError> {
    shown_buffers::present(port, index, surface)
}

/// `getargc`/`getargv`, for a backend that says what it started the process with.
pub fn register_process_arguments(
    registry: &mut Registry,
    arguments: crate::ProcessArguments,
) -> Result<(), RegistryError> {
    crate::ps5_arguments::register(registry, arguments)
}
