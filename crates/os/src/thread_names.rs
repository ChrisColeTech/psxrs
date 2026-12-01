//! Thread names: the one given to `scePthreadCreate`, replaced by `scePthreadRename(thread,
//! name)` (a null thread is EINVAL, a null name changes nothing, and the first 31 bytes are
//! kept) and read by `scePthreadGetname(thread, buffer)`: the name and its terminator, ESRCH
//! for a thread that is not running, EFAULT for a buffer that cannot be written.
//! reference-matched: shadPS4Plus `kernel/threads/pthread.cpp:402-413` (rename); rps5e
//! `ps5hle/pthread/mod.rs:858-868` (get name), `:335` (main's name before a rename).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::startup_thread_records::ThreadRecords;
use crate::{Args, GuestCallResult, Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const NO_SUCH_THREAD: u64 = 0x8002_0003;
const FAULT: u64 = 0x8002_000e;
/// A thread name's storage on the console, with its terminator.
const NAME_CAPACITY: usize = 32;
const MAIN: &[u8] = b"MainThread";
const GET_NAME: &str = "scePthreadGetname";

type Names = BTreeMap<u64, Vec<u8>>;

/// The names by thread handle. Every created thread has one (empty when it was given none), so
/// a running thread without one is main.
#[derive(Clone, Default)]
pub(crate) struct ThreadNames(Arc<Mutex<Names>>);

impl ThreadNames {
    fn lock(&self, call: &'static str) -> Result<MutexGuard<'_, Names>, RegistryError> {
        self.0
            .lock()
            .map_err(|_| RegistryError::new(call, "state", "lock poisoned"))
    }

    /// Names the thread `start` starts. The names are held meanwhile, so a new thread that
    /// asks for its name at once waits until it has one.
    pub(crate) fn named(
        &self,
        name: String,
        start: impl FnOnce() -> Result<GuestCallResult, RegistryError>,
    ) -> Result<GuestCallResult, RegistryError> {
        let mut names = self.lock("scePthreadCreate")?;
        let result = start()?;
        names.insert(result.thread, name.into_bytes());
        Ok(result)
    }
}

pub(crate) fn register(
    registry: &mut Registry,
    records: ThreadRecords,
) -> Result<ThreadNames, RegistryError> {
    let names = ThreadNames::default();
    let renamed = names.clone();
    registry.register_with_arity(
        "libkernel",
        "GBUY7ywdULE",
        "scePthreadRename",
        2,
        Arc::new(move |args| {
            let thread = args.integer(0).unwrap_or(0);
            let pointer = args.integer(1).unwrap_or(0);
            if thread == 0 {
                return Ok(Value::Integer(INVALID));
            }
            if pointer == 0 {
                return Ok(Value::Integer(0));
            }
            let mut name = Vec::new();
            for offset in 0..NAME_CAPACITY as u64 - 1 {
                let mut byte = [0u8];
                args.read_memory(pointer + offset, &mut byte)?;
                if byte[0] == 0 {
                    break;
                }
                name.push(byte[0]);
            }
            renamed.lock("scePthreadRename")?.insert(thread, name);
            Ok(Value::Integer(0))
        }),
    )?;
    let read = names.clone();
    registry.register_with_arity(
        "libkernel",
        "How7B8Oet6k",
        GET_NAME,
        2,
        Arc::new(move |args| get(args, &read, &records).map(Value::Integer)),
    )?;
    Ok(names)
}

fn get(
    args: &dyn Args,
    names: &ThreadNames,
    records: &ThreadRecords,
) -> Result<u64, RegistryError> {
    let (thread, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    let name = names.lock(GET_NAME)?.get(&thread).cloned();
    if thread == 0 || !records.running(args, thread)? {
        return Ok(NO_SUCH_THREAD);
    }
    let mut name = name.unwrap_or_else(|| MAIN.to_vec());
    name.push(0);
    if output == 0 || args.write_memory(output, &name).is_err() {
        return Ok(FAULT);
    }
    Ok(0)
}
