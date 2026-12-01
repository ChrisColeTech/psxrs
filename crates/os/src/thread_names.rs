//! `scePthreadRename(thread, name)`: a null thread is EINVAL, a null name changes nothing, and
//! otherwise the thread carries the new name (the first 31 bytes of it). The name is kept per
//! thread handle for the debugger-facing queries.
//! reference-matched: shadPS4Plus `kernel/threads/pthread.cpp:402-413`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
/// A thread name's storage on the console, with its terminator.
const NAME_CAPACITY: usize = 32;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let names = Arc::new(Mutex::new(BTreeMap::<u64, Vec<u8>>::new()));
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
            names
                .lock()
                .map_err(|_| RegistryError::new("scePthreadRename", "state", "lock poisoned"))?
                .insert(thread, name);
            Ok(Value::Integer(0))
        }),
    )
}
