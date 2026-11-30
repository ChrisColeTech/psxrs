use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

pub fn register_startup(
    registry: &mut Registry,
    direct_memory_size: u64,
) -> Result<(), RegistryError> {
    crate::startup_libc::register(registry)?;
    crate::startup_memory::register(registry, direct_memory_size)?;
    crate::startup_rwlock::register(registry)?;
    crate::startup_sync::register(registry)?;
    crate::startup_sysmodule::register(registry)?;
    crate::startup_thread_attributes::register(registry)?;
    crate::startup_tls::register(registry)?;
    registry.register(
        "libkernel",
        "aI+OeCz8xrQ",
        "scePthreadSelf",
        Arc::new(|args| {
            args.thread_pointer()
                .map(Value::Integer)
                .ok_or_else(|| RegistryError::new("scePthreadSelf", "thread", "not initialized"))
        }),
    )?;
    registry.register(
        "libkernel",
        "1j3S3n-tTW4",
        "sceKernelGetTscFrequency",
        Arc::new(|_| Ok(Value::Integer(crate::services::platform::tsc_frequency()?))),
    )
}
