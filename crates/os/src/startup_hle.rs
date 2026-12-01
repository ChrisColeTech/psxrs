use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

/// The kernel state other families build on: the event queues their events go to and the
/// lifecycle state their waits and threads end with.
#[derive(Clone)]
pub struct KernelServices {
    pub(crate) queues: crate::startup_event_queues::Queues,
    pub(crate) sync: crate::startup_sync::State,
}

pub fn register_startup(
    registry: &mut Registry,
    direct_memory_size: u64,
) -> Result<(), RegistryError> {
    register_kernel(registry, direct_memory_size).map(|_| ())
}

/// `register_startup`, returning the kernel state the graphics families register against.
pub fn register_kernel(
    registry: &mut Registry,
    direct_memory_size: u64,
) -> Result<KernelServices, RegistryError> {
    crate::startup_libc::register(registry)?;
    let audio = crate::services::platform::audio_host();
    crate::startup_audio_out::register_audio_out(registry, audio)?;
    crate::startup_memory::register(registry, direct_memory_size)?;
    crate::startup_net::register(registry)?;
    crate::startup_netctl::register(registry)?;
    crate::startup_save_data::register(registry)?;
    crate::startup_np::register(registry)?;
    crate::startup_rwlock::register(registry)?;
    let sync = crate::startup_sync::register(registry)?;
    crate::startup_cond::register(registry, Arc::clone(&sync))?;
    crate::startup_event_flags::register(registry, Arc::clone(&sync))?;
    crate::startup_semaphores::register(registry, Arc::clone(&sync))?;
    let queues = crate::startup_event_queues::register(registry, Arc::clone(&sync))?;
    crate::startup_condattr::register(registry)?;
    crate::startup_signals::register(registry)?;
    crate::startup_process::register(registry)?;
    crate::startup_heap_api::register(registry)?;
    crate::startup_heap_trace::register(registry)?;
    crate::startup_mmap::register(registry)?;
    crate::startup_mmap::register_msync(registry)?;
    crate::startup_sysmodule::register(registry)?;
    crate::startup_common_dialog::register(registry)?;
    crate::startup_disc_map::register(registry)?;
    crate::startup_console_write::register(registry)?;
    crate::startup_system_service::register(registry)?;
    crate::startup_user_service::register(registry)?;
    crate::startup_time::register(registry)?;
    crate::startup_time_zone::register(registry)?;
    crate::startup_sleep::register(registry)?;
    crate::startup_thread_specific::register(registry)?;
    crate::startup_process_time::register(registry)?;
    crate::startup_rtc::register(registry)?;
    crate::startup_app_content::register(registry)?;
    let attributes = crate::startup_thread_attributes::register(registry)?;
    crate::startup_threads::register(registry, attributes, Arc::clone(&sync))?;
    crate::startup_tls::register(registry)?;
    crate::startup_thread_exit::register(registry)?;
    crate::ult_threads::register(registry)?;
    crate::console_features::register(registry)?;
    crate::thread_names::register(registry)?;
    // Provisional (W-X6): a pad that is not connected. W-X8 delivers the real libScePad; the
    // merge that brings it from main removes `pad_port.rs` and this line.
    crate::pad_port::register(registry)?;
    registry.register(
        "libkernel",
        "3PtV6p3QNX4",
        "scePthreadEqual",
        Arc::new(|args| {
            Ok(Value::Integer(u64::from(
                args.integer(0) == args.integer(1),
            )))
        }),
    )?;
    registry.register(
        "libkernel",
        "aI+OeCz8xrQ",
        "scePthreadSelf",
        Arc::new(|args| {
            args.guest_call(crate::GuestCall::Current)
                .map(|result| Value::Integer(result.thread))
        }),
    )?;
    registry.register(
        "libkernel",
        "1j3S3n-tTW4",
        "sceKernelGetTscFrequency",
        Arc::new(|_| Ok(Value::Integer(crate::services::platform::tsc_frequency()?))),
    )?;
    crate::startup_posix::register(registry)?;
    Ok(KernelServices { queues, sync })
}
