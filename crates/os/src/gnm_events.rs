//! libSceGnmDriver's events on kernel event queues: `sceGnmAddEqEvent(queue, id, udata)` adds a
//! GraphicsCore event whose ident and data are `id` (0x40 is the end-of-pipe interrupt),
//! `sceGnmDeleteEqEvent(queue, id)` removes it, and `sceGnmGetEqEventType(event)` reads a
//! delivered event's data, which is that id. Raising the events is the command executor's
//! (an end-of-pipe packet triggers the id on every queue that added it), which has not landed.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:125-156` (a null queue EBADF; ident,
//! filter -14, data = id, udata), `:269-281` (delete; a null queue EBADF), `:897-900` (the type
//! is the event's data).

use std::sync::Arc;

use crate::event_queue_system::{add, remove};
use crate::startup_event_queues::BAD_HANDLE;
use crate::startup_hle::KernelServices;
use crate::{Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
/// The kernel event filter of the GPU's events.
pub(crate) const FILTER_GRAPHICS: i16 = -14;

/// Registers the GnmDriver family's event calls against the kernel's event queues.
pub fn register_gnm_driver(
    registry: &mut Registry,
    kernel: &KernelServices,
) -> Result<(), RegistryError> {
    crate::gnm_init::register(registry)?;
    let queues = kernel.queues.clone();
    registry.register(
        LIBRARY,
        "b0xyllnVY-I",
        "sceGnmAddEqEvent",
        Arc::new(move |args| {
            let integer = |index| args.integer(index).unwrap_or(0);
            let ident = integer(1);
            let code = add(&queues, integer(0), ident, FILTER_GRAPHICS, integer(2))?;
            if code == 0 {
                // the event's data is its id from the start (`sceGnmGetEqEventType`)
                crate::event_queue_system::set_data(&queues, integer(0), ident, FILTER_GRAPHICS)?;
            }
            Ok(Value::Integer(code))
        }),
    )?;
    let queues = kernel.queues.clone();
    registry.register(
        LIBRARY,
        "PVT+fuoS9gU",
        "sceGnmDeleteEqEvent",
        Arc::new(move |args| {
            let integer = |index| args.integer(index).unwrap_or(0);
            if queues.find(integer(0))?.is_none() {
                return Ok(Value::Integer(BAD_HANDLE));
            }
            remove(&queues, integer(0), integer(1), FILTER_GRAPHICS)?;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "UoYY0DWMC0U",
        "sceGnmGetEqEventType",
        1,
        Arc::new(|args| {
            let event = args.integer(0).unwrap_or(0);
            if event == 0 {
                let name = "sceGnmGetEqEventType";
                return Err(RegistryError::new(name, "event", "null event pointer"));
            }
            let mut data = [0u8; 8];
            args.read_memory(event + 16, &mut data)?;
            Ok(Value::Integer(u64::from_le_bytes(data) as u32 as u64))
        }),
    )
}
