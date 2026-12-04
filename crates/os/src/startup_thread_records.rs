//! Running threads' attributes, and the queries over them: `scePthreadAttrGet` copies a live
//! thread's attributes into an attribute object, `scePthreadAttrGetaffinity` reads an object's CPU
//! mask (PS4 libc counts the CPUs it may use from the main thread's). A thread's attributes are
//! recorded when `scePthreadCreate` starts it and dropped when it exits or is joined; the calling
//! thread without a record is the main thread, which runs with the default attributes.
//! reference-matched: AnyPS5-ps4 `core/libs/prx/libkernel/Pthread/src/Attr.cpp:89-111` (live-thread
//! copy, ESRCH, EINVAL), shadPS4Plus `src/core/libraries/kernel/threads/pthread_attr.cpp:213-246`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::startup_attributes::read_pointer;
use crate::startup_sync::current_thread;
use crate::startup_thread_attributes::{ThreadAttribute, ThreadAttributes};
use crate::{Args, Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const NO_SUCH_THREAD: u64 = 0x8002_0003;

#[derive(Clone, Default)]
pub(crate) struct ThreadRecords(
    Arc<Mutex<BTreeMap<u64, ThreadAttribute>>>,
    /// Every thread `scePthreadCreate` made, ended or not.
    crate::late_modules::CreatedThreads,
);

impl ThreadRecords {
    fn values(
        &self,
        name: &'static str,
    ) -> Result<std::sync::MutexGuard<'_, BTreeMap<u64, ThreadAttribute>>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new(name, "thread records", "lock poisoned"))
    }

    pub(crate) fn started(&self, thread: u64, value: ThreadAttribute) -> Result<(), RegistryError> {
        self.1.add(thread)?;
        self.values("scePthreadCreate")?.insert(thread, value);
        Ok(())
    }

    pub(crate) fn created(&self) -> crate::late_modules::CreatedThreads {
        self.1.clone()
    }

    pub(crate) fn ended(&self, thread: u64) -> Result<(), RegistryError> {
        self.values("thread end")?.remove(&thread);
        self.1.remove(thread)
    }

    /// Whether `thread` runs: it has a record, or it is the calling thread (main has none until
    /// its attributes are first asked for; to another thread it is unknown until then).
    pub(crate) fn running(&self, args: &dyn Args, thread: u64) -> Result<bool, RegistryError> {
        let recorded = self.values("thread state")?.contains_key(&thread);
        Ok(recorded || thread == current_thread(args)?)
    }

    /// Applies `change` to a live thread's attributes and returns the result: the calling thread
    /// without a record (main) starts from the defaults and keeps a record from then on; any other
    /// thread without a record is not running (None).
    pub(crate) fn update(
        &self,
        args: &dyn Args,
        thread: u64,
        change: impl FnOnce(&mut ThreadAttribute),
    ) -> Result<Option<ThreadAttribute>, RegistryError> {
        let current = current_thread(args)?;
        let mut values = self.values("thread attributes")?;
        let value = match values.get_mut(&thread) {
            Some(value) => value,
            None if thread == current => values.entry(thread).or_insert(ThreadAttribute::DEFAULT),
            None => return Ok(None),
        };
        change(value);
        Ok(Some(*value))
    }
}

pub(crate) fn register(
    registry: &mut Registry,
    attributes: ThreadAttributes,
    records: ThreadRecords,
) -> Result<(), RegistryError> {
    let copy = attributes.clone();
    registry.register(
        "libkernel",
        "x1X76arYMxU",
        "scePthreadAttrGet",
        Arc::new(move |args| attribute_get(args, &copy, &records)),
    )?;
    registry.register(
        "libkernel",
        "8+s5BzZjxSg",
        "scePthreadAttrGetaffinity",
        Arc::new(move |args| {
            let (pointer, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            if pointer == 0 || output == 0 {
                return Ok(Value::Integer(INVALID));
            }
            let Some(attribute) = attributes.get(read_pointer(args, pointer)?)? else {
                return Ok(Value::Integer(INVALID));
            };
            args.write_memory(output, &attribute.affinity.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}

fn attribute_get(
    args: &dyn Args,
    attributes: &ThreadAttributes,
    records: &ThreadRecords,
) -> Result<Value, RegistryError> {
    let (thread, pointer) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if thread == 0 || pointer == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let handle = read_pointer(args, pointer)?;
    let recorded = records.values("scePthreadAttrGet")?.get(&thread).copied();
    let value = match recorded {
        Some(value) => value,
        None if thread == current_thread(args)? => ThreadAttribute::DEFAULT,
        None => return Ok(Value::Integer(NO_SUCH_THREAD)),
    };
    Ok(Value::Integer(
        if attributes.update(handle, |old| *old = value)?.is_some() {
            0
        } else {
            INVALID
        },
    ))
}
