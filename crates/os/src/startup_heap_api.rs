//! `_sceKernelRtldSetApplicationHeapAPI`: libc's `_malloc_init` hands the runtime linker its
//! allocator table (malloc, free, calloc, realloc, memalign, posix_memalign, and four more), which
//! the linker uses for module TLS blocks. The ten pointers are copied; malloc and free are
//! required, and an active table is never replaced by a different one. reference-matched:
//! AnyPS5-ps4 `core/libs/prx/libkernel/System/src/Rtld.cpp:29,87-97,103-105,131-133`;
//! shadPS4Plus `src/core/linker.h:56-70` (the table layout), `kernel/memory.cpp:363-366`.

use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const NAME: &str = "_sceKernelRtldSetApplicationHeapAPI";
const ENTRIES: usize = 10;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    // The registered table: `[malloc, free, calloc, realloc, memalign, ...]`.
    let state: Arc<Mutex<Option<[u64; ENTRIES]>>> = Arc::default();
    registry.register(
        "libkernel",
        "p5EcQeEeJAE",
        NAME,
        Arc::new(move |args| set(args, &state)),
    )
}

fn set(args: &dyn Args, state: &Mutex<Option<[u64; ENTRIES]>>) -> Result<Value, RegistryError> {
    let address = args.integer(0).unwrap_or(0);
    if address == 0 {
        return Err(RegistryError::new(NAME, "api", "null allocator table"));
    }
    let mut bytes = [0u8; ENTRIES * 8];
    args.read_memory(address, &mut bytes)?;
    let mut replacement = [0u64; ENTRIES];
    for (entry, chunk) in replacement.iter_mut().zip(bytes.as_chunks::<8>().0) {
        *entry = u64::from_le_bytes(*chunk);
    }
    if replacement[0] == 0 || replacement[1] == 0 {
        return Err(RegistryError::new(
            NAME,
            "api",
            "malloc and free are required",
        ));
    }
    let mut active = state
        .lock()
        .map_err(|_| RegistryError::new(NAME, "state", "lock poisoned"))?;
    if active.is_some_and(|current| current != replacement) {
        return Err(RegistryError::new(
            NAME,
            "api",
            "an active allocator cannot be replaced",
        ));
    }
    *active = Some(replacement);
    Ok(Value::Integer(0))
}
