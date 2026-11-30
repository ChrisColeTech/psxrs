//! Readers over a guest `SceKernelEvent` (ident u64 at 0, filter s16 at 8, udata u64 at 24):
//! `sceKernelGetEventId`, `sceKernelGetEventFilter` (the filter widened to an int) and
//! `sceKernelGetEventUserData`. A null event is refused by name, as shadPS4 asserts on it.
//! reference-matched: shadPS4Plus `kernel/equeue.cpp:451-484`, `equeue.h` (`SceKernelEvent`).

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

type Field = fn(&[u8; 32]) -> u64;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let readers: [(&str, &str, Field); 3] = [
        ("mJ7aghmgvfc", "sceKernelGetEventId", |event| {
            u64::from_le_bytes([
                event[0], event[1], event[2], event[3], event[4], event[5], event[6], event[7],
            ])
        }),
        ("23CPPI1tyBY", "sceKernelGetEventFilter", |event| {
            i64::from(i16::from_le_bytes([event[8], event[9]])) as u32 as u64
        }),
        ("vz+pg2zdopI", "sceKernelGetEventUserData", |event| {
            u64::from_le_bytes([
                event[24], event[25], event[26], event[27], event[28], event[29], event[30],
                event[31],
            ])
        }),
    ];
    for (nid, name, field) in readers {
        registry.register_with_arity(
            "libkernel",
            nid,
            name,
            1,
            Arc::new(move |args| {
                let event = args.integer(0).unwrap_or(0);
                if event == 0 {
                    return Err(RegistryError::new(name, "event", "null event pointer"));
                }
                let mut bytes = [0u8; 32];
                args.read_memory(event, &mut bytes)?;
                Ok(Value::Integer(field(&bytes)))
            }),
        )?;
    }
    Ok(())
}
