use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::startup_attributes::Attributes;
use crate::{Args, GuestCall, LIFECYCLE_STOP, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;

#[derive(Default)]
pub(crate) struct MutexObject {
    pub(crate) kind: u32,
    pub(crate) owner: u64,
    pub(crate) depth: u32,
}

#[derive(Default)]
pub(crate) struct ConditionObject {
    pub(crate) waiters: u32,
    pub(crate) wakes: u32,
}

#[derive(Default)]
pub(crate) struct Objects {
    pub(crate) mutexes: BTreeMap<u64, Box<MutexObject>>,
    pub(crate) conditions: BTreeMap<u64, Box<ConditionObject>>,
}

pub(crate) struct SyncState {
    objects: Mutex<Objects>,
    pub(crate) wake: Condvar,
    pub(crate) once: Mutex<BTreeMap<u64, u8>>,
    pub(crate) once_wake: Condvar,
    stopped: AtomicBool,
}

impl Default for SyncState {
    fn default() -> Self {
        Self {
            objects: Mutex::default(),
            wake: Condvar::new(),
            once: Mutex::default(),
            once_wake: Condvar::new(),
            stopped: AtomicBool::new(false),
        }
    }
}

impl SyncState {
    /// Requests a lifecycle stop: blocked waiters break with a named refusal
    /// (`LIFECYCLE_STOP`) instead of ever returning a modeled result.
    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.wake.notify_all();
        self.once_wake.notify_all();
    }

    pub(crate) fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

pub(crate) type State = Arc<SyncState>;

pub(crate) fn register(registry: &mut Registry) -> Result<State, RegistryError> {
    let attributes = Attributes::default();
    attributes.register(registry)?;
    let state: State = Arc::new(SyncState::default());
    registry.set_lifecycle_stop({
        let stop_state = Arc::clone(&state);
        Arc::new(move || stop_state.stop())
    })?;
    register_mutex_init(registry, attributes, Arc::clone(&state))?;
    crate::startup_mutex::register(registry, Arc::clone(&state))?;
    Ok(state)
}

fn register_mutex_init(
    registry: &mut Registry,
    attributes: Attributes,
    state: State,
) -> Result<(), RegistryError> {
    registry.register(
        LIBKERNEL,
        "cmo1RIYva9o",
        "scePthreadMutexInit",
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            let attribute = args.integer(1).unwrap_or(0);
            if output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let Some(kind) = attributes.kind(args, attribute)? else {
                return Ok(Value::Integer(INVALID));
            };
            let mut object = Box::new(MutexObject {
                kind,
                ..MutexObject::default()
            });
            let address = (&mut *object as *mut MutexObject) as u64;
            args.write_memory(output, &address.to_le_bytes())?;
            objects(&state, "scePthreadMutexInit")?
                .mutexes
                .insert(address, object);
            Ok(Value::Integer(0))
        }),
    )
}

pub(crate) fn current_thread(args: &dyn Args) -> Result<u64, RegistryError> {
    args.guest_call(GuestCall::Current)
        .map(|result| result.thread)
}

pub(crate) fn objects<'a>(
    state: &'a State,
    name: &'static str,
) -> Result<MutexGuard<'a, Objects>, RegistryError> {
    state
        .objects
        .lock()
        .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
}

pub(crate) fn wait<'a>(
    state: &'a State,
    values: MutexGuard<'a, Objects>,
    name: &'static str,
) -> Result<MutexGuard<'a, Objects>, RegistryError> {
    if state.stopped() {
        return Err(RegistryError::new(
            LIFECYCLE_STOP,
            name,
            "stop requested while blocked in a wait",
        ));
    }
    state
        .wake
        .wait(values)
        .map_err(|_| RegistryError::new(name, "state", "wait lock poisoned"))
}
