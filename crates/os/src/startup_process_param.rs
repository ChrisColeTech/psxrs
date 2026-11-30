//! `sceKernelGetProcParam`: the address of the main executable's process parameters (its
//! `PT_SCE_PROC_PARAM` segment as mapped), or 0 for a process without one. libc's `_malloc_init`
//! reads its heap and replacement-allocator settings from it during libc's module init.
//! reference-matched: shadPS4Plus `src/core/libraries/kernel/process.cpp:34-37` (the linker's
//! process-parameter pointer), AnyPS5-ps4 `libkernel/System/src/Process.cpp:442-444`.

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

/// Registers `sceKernelGetProcParam` over the mapped process-parameter address, if any.
pub fn register_process_parameters(
    registry: &mut Registry,
    address: Option<u64>,
) -> Result<(), RegistryError> {
    let address = address.unwrap_or(0);
    registry.register(
        "libkernel",
        "959qrazPIrg",
        "sceKernelGetProcParam",
        Arc::new(move |_| Ok(Value::Integer(address))),
    )
}
