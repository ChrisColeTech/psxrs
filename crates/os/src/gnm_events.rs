//! libSceGnmDriver's events on kernel event queues: `sceGnmAddEqEvent(queue, id, udata)` adds a
//! GraphicsCore event whose ident and data are `id` (0x40 is the end-of-pipe interrupt),
//! `sceGnmDeleteEqEvent(queue, id)` removes it, and `sceGnmGetEqEventType(event)` reads a
//! delivered event's data, which is that id. The submit calls raise them: an end-of-pipe
//! packet's interrupt triggers its id on every queue that added it (`Driver::raise`).
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:125-156` (a null queue EBADF; ident,
//! filter -14, data = id, udata), `:269-281` (delete; a null queue EBADF), `:897-900` (the type
//! is the event's data).

use std::sync::{Arc, Mutex};

use crate::event_queue_system::{add, remove, trigger};
use crate::startup_event_queues::{BAD_HANDLE, Queues};
use crate::startup_hle::KernelServices;
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
/// The kernel event filter of the GPU's events.
pub(crate) const FILTER_GRAPHICS: i16 = -14;

/// The driver's state the event calls and the submit calls share.
pub(crate) struct Driver {
    queues: Queues,
    /// The compute queues' rings, which `sceGnmDingDong` submits.
    pub(crate) compute: crate::gnm_compute::ComputeQueues,
    /// Every (queue, id) a title added.
    added: Mutex<Vec<(u64, u64)>>,
    /// Whether a submit has run since the last `sceGnmSubmitDone`.
    pub(crate) frame_open: Mutex<bool>,
}

/// The GnmDriver family as registered: what the submit calls register against.
#[derive(Clone)]
pub struct GnmDriver(pub(crate) Arc<Driver>);

impl Driver {
    fn added(&self) -> Result<std::sync::MutexGuard<'_, Vec<(u64, u64)>>, RegistryError> {
        self.added
            .lock()
            .map_err(|_| RegistryError::new(LIBRARY, "events", "lock poisoned"))
    }

    /// Triggers GraphicsCore event `ident` on every queue that added it.
    pub(crate) fn raise(&self, ident: u64) -> Result<(), RegistryError> {
        let queues: Vec<u64> = self.added()?.iter().map(|entry| entry.0).collect();
        for queue in queues {
            trigger(&self.queues, queue, ident, FILTER_GRAPHICS, ident)?;
        }
        Ok(())
    }

    fn add(&self, args: &dyn Args) -> Result<Value, RegistryError> {
        let integer = |index| args.integer(index).unwrap_or(0);
        let (queue, ident) = (integer(0), integer(1));
        let code = add(&self.queues, queue, ident, FILTER_GRAPHICS, integer(2))?;
        if code == 0 {
            // the event's data is its id from the start (`sceGnmGetEqEventType`)
            crate::event_queue_system::set_data(&self.queues, queue, ident, FILTER_GRAPHICS)?;
            let mut added = self.added()?;
            if !added.contains(&(queue, ident)) {
                added.push((queue, ident));
            }
        }
        Ok(Value::Integer(code))
    }

    fn delete(&self, args: &dyn Args) -> Result<Value, RegistryError> {
        let integer = |index| args.integer(index).unwrap_or(0);
        let (queue, ident) = (integer(0), integer(1));
        if self.queues.find(queue)?.is_none() {
            return Ok(Value::Integer(BAD_HANDLE));
        }
        remove(&self.queues, queue, ident, FILTER_GRAPHICS)?;
        self.added()?.retain(|entry| *entry != (queue, ident));
        Ok(Value::Integer(0))
    }
}

/// Registers the GnmDriver family's event calls and command writers against the kernel's
/// event queues. The submit calls are `register_gnm_submit`'s.
pub fn register_gnm_driver(
    registry: &mut Registry,
    kernel: &KernelServices,
) -> Result<GnmDriver, RegistryError> {
    crate::gnm_init::register(registry)?;
    crate::gnm_shaders::register(registry)?;
    crate::gnm_shaders2::register(registry)?;
    crate::gnm_draws::register(registry)?;
    crate::gnm_draws2::register(registry)?;
    crate::gnm_dispatch::register(registry)?;
    crate::gnm_markers::register(registry)?;
    crate::gnm_queries::register(registry)?;
    crate::gnm_state::register(registry)?;
    let driver = Arc::new(Driver {
        queues: kernel.queues.clone(),
        compute: crate::gnm_compute::register(registry)?,
        added: Mutex::new(Vec::new()),
        frame_open: Mutex::new(false),
    });
    let state = Arc::clone(&driver);
    let add = Arc::new(move |args: &dyn Args| state.add(args));
    registry.register(LIBRARY, "b0xyllnVY-I", "sceGnmAddEqEvent", add)?;
    let state = Arc::clone(&driver);
    let delete = Arc::new(move |args: &dyn Args| state.delete(args));
    registry.register(LIBRARY, "PVT+fuoS9gU", "sceGnmDeleteEqEvent", delete)?;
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
    )?;
    Ok(GnmDriver(driver))
}
