//! Process-level queries with no state: `getpagesize` (16 KiB pages) and the yields
//! (`sched_yield`, `scePthreadYield`), which give up the host thread's time slice and return 0.
//! reference-matched: shadPS4Plus `src/core/libraries/kernel/kernel.cpp:222-224,283` and
//! `threads/pthread.cpp:330-337,683-688`.

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const PAGE_SIZE: u64 = 0x4000;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "k+AXqu2-eBc",
        "getpagesize",
        Arc::new(|_| Ok(Value::Integer(PAGE_SIZE))),
    )?;
    for (nid, name) in [
        ("6XG4B33N09g", "sched_yield"),
        ("T72hz6ffq08", "scePthreadYield"),
    ] {
        registry.register(
            LIBKERNEL,
            nid,
            name,
            Arc::new(|_| {
                std::thread::yield_now();
                Ok(Value::Integer(0))
            }),
        )?;
    }
    Ok(())
}
