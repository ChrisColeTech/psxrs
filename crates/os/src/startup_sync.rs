use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::guest_objects::GuestObjects;
use crate::startup_attributes::Attributes;
use crate::{Args, GuestCall, LIFECYCLE_STOP, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
/// `m_flags` in the guest's `pthread_mutex`, after the 0x20-byte `umutex`.
const MUTEX_FLAGS: u64 = 0x20;

#[derive(Default)]
pub(crate) struct MutexObject {
    pub(crate) kind: u32,
    pub(crate) owner: u64,
    pub(crate) depth: u32,
    /// Where the threads that wait for this mutex sleep. Whoever frees the mutex takes this
    /// under the state lock and notifies it afterwards. A waiter looks at the owner and falls
    /// asleep here in one hold of that lock, so it cannot miss the notification.
    pub(crate) wake: Arc<Condvar>,
}

pub(crate) use crate::startup_cond_waiters::ConditionObject;

#[derive(Default)]
pub(crate) struct Objects {
    /// Keyed by the guest address of the mutex's object (`guest_objects`).
    pub(crate) mutexes: BTreeMap<u64, MutexObject>,
    pub(crate) conditions: BTreeMap<u64, Box<ConditionObject>>,
}

pub(crate) struct SyncState {
    objects: Mutex<Objects>,
    pub(crate) memory: GuestObjects,
    pub(crate) once: Mutex<BTreeMap<u64, u8>>,
    pub(crate) once_wake: Condvar,
    stopped: AtomicBool,
    #[cfg(test)]
    probe: tests::Probe,
}

impl Default for SyncState {
    fn default() -> Self {
        Self {
            objects: Mutex::default(),
            memory: GuestObjects::default(),
            once: Mutex::default(),
            once_wake: Condvar::new(),
            stopped: AtomicBool::new(false),
            #[cfg(test)]
            probe: tests::Probe::default(),
        }
    }
}

impl SyncState {
    /// Requests a lifecycle stop: blocked waiters break with a named refusal
    /// (`LIFECYCLE_STOP`) instead of ever returning a modeled result.
    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        // A waiter holds this lock from its look at the flag until it sleeps, so it has seen the
        // flag or is asleep by now. A poisoned lock must not keep the others asleep.
        let values = self
            .objects
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mutexes = values.mutexes.values().map(|object| &object.wake);
        let conditions = values.conditions.values().map(|object| &object.wake);
        mutexes.chain(conditions).for_each(|wake| wake.notify_all());
        drop(values);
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
            let name = "scePthreadMutexInit";
            let mut values = objects(&state, name)?;
            let address = create_mutex(args, &state, &mut values, kind, name)?;
            args.write_memory(output, &address.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}

/// A new mutex of `kind` in guest memory, its `m_flags` (+0x20) holding the type as the console's
/// `pthread_mutex` does (shadPS4Plus `threads/pthread.h:27-30,47-58`).
pub(crate) fn create_mutex(
    args: &dyn Args,
    state: &State,
    values: &mut Objects,
    kind: u32,
    name: &str,
) -> Result<u64, RegistryError> {
    let address = state.memory.allocate(args, name)?;
    args.write_memory(address + MUTEX_FLAGS, &kind.to_le_bytes())?;
    crate::startup_mutex::image::seal(args, address, kind)?;
    crate::startup_mutex::image::made(args, address, kind, name);
    values.mutexes.insert(
        address,
        MutexObject {
            kind,
            ..MutexObject::default()
        },
    );
    Ok(address)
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

/// Sleeps on `wake`, which belongs to the object the caller has just looked at under `values`.
pub(crate) fn wait<'a>(
    state: &'a State,
    wake: &Condvar,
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
    #[cfg(test)]
    state.probe.sleeping(wake);
    let values = wake.wait(values);
    #[cfg(test)]
    state.probe.woke();
    values.map_err(|_| RegistryError::new(name, "state", "wait lock poisoned"))
}

/// `wait` that also ends at `deadline`: true when it has passed.
pub(crate) fn wait_until<'a>(
    state: &'a State,
    wake: &Condvar,
    values: MutexGuard<'a, Objects>,
    deadline: Option<std::time::Instant>,
    name: &'static str,
) -> Result<(MutexGuard<'a, Objects>, bool), RegistryError> {
    let Some(deadline) = deadline else {
        return wait(state, wake, values, name).map(|values| (values, false));
    };
    crate::startup_blocking::step(state, wake, values, Some(deadline), name)
}

#[cfg(test)]
#[path = "tests/startup_sync.rs"]
mod tests;
