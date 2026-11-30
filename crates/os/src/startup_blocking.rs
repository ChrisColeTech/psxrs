//! Shared blocking for the kernel's counting objects (event flags, semaphores): a wait step that
//! sleeps on the object's condition until it is notified, the caller's deadline passes, or a
//! lifecycle stop is requested (then the wait breaks with `LIFECYCLE_STOP`, as the mutex and
//! condition waits do), and the `u32` microsecond timeout the kernel calls take by pointer.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::startup_sync::State;
use crate::{Args, LIFECYCLE_STOP, RegistryError};

/// How long one step sleeps before it looks at the stop flag again.
const STEP: Duration = Duration::from_millis(50);

/// One step of a blocking wait; true when the deadline has passed.
pub(crate) fn step<'a, T>(
    sync: &State,
    wake: &Condvar,
    guard: MutexGuard<'a, T>,
    deadline: Option<Instant>,
    name: &'static str,
) -> Result<(MutexGuard<'a, T>, bool), RegistryError> {
    if sync.stopped() {
        return Err(RegistryError::new(
            LIFECYCLE_STOP,
            name,
            "stop requested while blocked in a wait",
        ));
    }
    let slice = match deadline {
        Some(deadline) => {
            let now = Instant::now();
            if now >= deadline {
                return Ok((guard, true));
            }
            (deadline - now).min(STEP)
        }
        None => STEP,
    };
    let (guard, _) = wake
        .wait_timeout(guard, slice)
        .map_err(|_| RegistryError::new(name, "state", "wait lock poisoned"))?;
    Ok((guard, false))
}

/// The objects of one kind by handle: ids counted from 1, never host addresses.
pub(crate) struct Handles<T>(Arc<Mutex<Table<T>>>);

/// The last handle given out and the live objects.
type Table<T> = (u64, BTreeMap<u64, Arc<T>>);

impl<T> Clone for Handles<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Default for Handles<T> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new((0, BTreeMap::new()))))
    }
}

impl<T> Handles<T> {
    fn table(&self) -> Result<MutexGuard<'_, Table<T>>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new("kernel objects", "handles", "lock poisoned"))
    }

    pub(crate) fn insert(&self, value: T) -> Result<u64, RegistryError> {
        let mut table = self.table()?;
        table.0 += 1;
        let handle = table.0;
        table.1.insert(handle, Arc::new(value));
        Ok(handle)
    }

    pub(crate) fn find(&self, handle: u64) -> Result<Option<Arc<T>>, RegistryError> {
        Ok(self.table()?.1.get(&handle).cloned())
    }

    pub(crate) fn remove(&self, handle: u64) -> Result<Option<Arc<T>>, RegistryError> {
        Ok(self.table()?.1.remove(&handle))
    }
}

/// A wait's timeout: the microseconds at `pointer` (none when null) and when they run out.
pub(crate) struct Timeout {
    pointer: u64,
    deadline: Option<Instant>,
    micros: u32,
}

impl Timeout {
    pub(crate) fn read(args: &dyn Args, pointer: u64) -> Result<Self, RegistryError> {
        if pointer == 0 {
            return Ok(Self {
                pointer,
                deadline: None,
                micros: 0,
            });
        }
        let mut bytes = [0; 4];
        args.read_memory(pointer, &mut bytes)?;
        let micros = u32::from_le_bytes(bytes);
        Ok(Self {
            pointer,
            deadline: Some(Instant::now() + Duration::from_micros(u64::from(micros))),
            micros,
        })
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// Writes the unused microseconds back (0 once the deadline has passed).
    pub(crate) fn write_remaining(&self, args: &dyn Args) -> Result<(), RegistryError> {
        let Some(deadline) = self.deadline else {
            return Ok(());
        };
        let left = deadline
            .saturating_duration_since(Instant::now())
            .as_micros();
        let left = u32::try_from(left).unwrap_or(u32::MAX).min(self.micros);
        args.write_memory(self.pointer, &left.to_le_bytes())
    }
}
