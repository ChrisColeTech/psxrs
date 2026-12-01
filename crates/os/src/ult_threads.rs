//! libSceUlt's user-level threads, run as ordinary guest threads (one host thread each):
//! `sceUltInitialize`, `sceUltUlthreadRuntimeGetWorkAreaSize`, `_sceUltUlthreadRuntimeCreate`,
//! `sceUltUlthreadRuntimeDestroy`, `_sceUltUlthreadOptParamInitialize`, `_sceUltUlthreadCreate`,
//! `sceUltUlthreadJoin` and `sceUltUlthreadYield`. A runtime is a record of its limits; an
//! ulthread is a guest thread started at `entry(arg)`, joined for its 32-bit status; a yield
//! gives up the host time slice. The ulthread's own context buffer is not its stack here: the
//! backend gives every guest thread a stack (at least as large as that buffer).
//! reference-matched: rps5e `crates/ps5hle/src/ult.rs:22-29` (error codes), `:267-269`
//! (initialize answers 0), `:298-312` (the 16-byte option block: null NULL, misaligned
//! ALIGNMENT), `:850-888` (work-area size `max * 256 + workers * 16 KiB`; the runtime's 4096
//! zeroed bytes; destroy: unknown STATE, live ulthreads BUSY), `:890-947` (create: the runtime
//! is the seventh argument; null object, entry, context or runtime NULL; unknown runtime or a
//! reused object STATE; the object's 512 zeroed bytes), `:927-985` (join and yield).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, GuestCall, GuestThreadContext, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceUlt";
const NULL: u64 = 0x8081_0001;
const ALIGNMENT: u64 = 0x8081_0002;
const STATE: u64 = 0x8081_0006;
const BUSY: u64 = 0x8081_0007;
const RUNTIME_BYTES: usize = 4096;
const ULTHREAD_BYTES: usize = 512;
const OPTION_BYTES: usize = 16;
const MINIMUM_STACK: u64 = 0x4_0000;
const NAME_LIMIT: usize = 32;

#[derive(Default)]
struct Tables {
    /// Runtime object address -> (ulthread limit, worker count).
    runtimes: BTreeMap<u64, (u32, u32)>,
    /// Ulthread object address -> (runtime, guest thread).
    ulthreads: BTreeMap<u64, (u64, u64)>,
}

type State = Arc<Mutex<Tables>>;
type Function = fn(&dyn Args, &State) -> Result<u64, RegistryError>;

fn lock(state: &State) -> Result<MutexGuard<'_, Tables>, RegistryError> {
    state
        .lock()
        .map_err(|_| RegistryError::new(LIBRARY, "state", "lock poisoned"))
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = State::default();
    let functions: [(&str, &str, usize, Function); 8] = [
        ("hZIg1EWGsHM", "sceUltInitialize", 0, |_, _| Ok(0)),
        (
            "grs2pbc2awM",
            "sceUltUlthreadRuntimeGetWorkAreaSize",
            2,
            |args, _| {
                let (limit, workers) = (word(args, 0), word(args, 1));
                Ok((limit * 256 + workers * 16 * 1024 + 7) & !7)
            },
        ),
        ("jw9FkZBXo-g", "_sceUltUlthreadRuntimeCreate", 7, runtime),
        ("-gxcs521SvA", "sceUltUlthreadRuntimeDestroy", 1, destroy),
        (
            "vIuen2qlRmo",
            "_sceUltUlthreadOptParamInitialize",
            2,
            |args, _| {
                let option = args.integer(0).unwrap_or(0);
                if option == 0 || option & 7 != 0 {
                    return Ok(if option == 0 { NULL } else { ALIGNMENT });
                }
                args.write_memory(option, &[0; OPTION_BYTES])?;
                Ok(0)
            },
        ),
        ("znI3q8S7KQ4", "_sceUltUlthreadCreate", 9, create),
        ("gCeAI57LGgI", "sceUltUlthreadJoin", 2, join),
        ("HFd-lpjGxJA", "sceUltUlthreadYield", 0, |_, _| {
            std::thread::yield_now();
            Ok(0)
        }),
    ];
    for (nid, name, arity, function) in functions {
        let state = Arc::clone(&state);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            arity,
            Arc::new(move |args| function(args, &state).map(Value::Integer)),
        )?;
    }
    Ok(())
}

fn word(args: &dyn Args, index: usize) -> u64 {
    u64::from(args.integer(index).unwrap_or(0) as u32)
}

fn runtime(args: &dyn Args, state: &State) -> Result<u64, RegistryError> {
    let object = args.integer(0).unwrap_or(0);
    if object == 0 {
        return Ok(NULL);
    }
    args.write_memory(object, &[0; RUNTIME_BYTES])?;
    let limits = (word(args, 2) as u32, word(args, 3) as u32);
    lock(state)?.runtimes.insert(object, limits);
    Ok(0)
}

fn destroy(args: &dyn Args, state: &State) -> Result<u64, RegistryError> {
    let object = args.integer(0).unwrap_or(0);
    if object == 0 {
        return Ok(NULL);
    }
    let mut tables = lock(state)?;
    if !tables.runtimes.contains_key(&object) {
        return Ok(STATE);
    }
    if tables.ulthreads.values().any(|(owner, _)| *owner == object) {
        return Ok(BUSY);
    }
    tables.runtimes.remove(&object);
    Ok(0)
}

fn create(args: &dyn Args, state: &State) -> Result<u64, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (object, entry, context) = (integer(0), integer(2), integer(4));
    let owner = args.stack(0).unwrap_or(0);
    if object == 0 || entry == 0 || context == 0 || owner == 0 {
        return Ok(NULL);
    }
    {
        let tables = lock(state)?;
        if !tables.runtimes.contains_key(&owner) || tables.ulthreads.contains_key(&object) {
            return Ok(STATE);
        }
    }
    args.write_memory(object, &[0; ULTHREAD_BYTES])?;
    let mut name = [0u8; NAME_LIMIT];
    if integer(1) != 0 {
        args.read_memory(integer(1), &mut name)?;
    }
    let length = name.iter().position(|byte| *byte == 0).unwrap_or(0);
    let spawned = args.guest_call(GuestCall::Spawn(GuestThreadContext {
        entry,
        argument: integer(3),
        stack_size: integer(5).max(MINIMUM_STACK),
        detached: false,
        priority: 0,
        name: String::from_utf8_lossy(&name[..length]).into_owned(),
    }))?;
    lock(state)?
        .ulthreads
        .insert(object, (owner, spawned.thread));
    Ok(0)
}

fn join(args: &dyn Args, state: &State) -> Result<u64, RegistryError> {
    let (object, status) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if object == 0 {
        return Ok(NULL);
    }
    let Some((_, thread)) = lock(state)?.ulthreads.get(&object).copied() else {
        return Ok(STATE);
    };
    let ended = args.guest_call(GuestCall::Join { thread })?;
    if status != 0 {
        args.write_memory(status, &(ended.value as u32).to_le_bytes())?;
    }
    lock(state)?.ulthreads.remove(&object);
    Ok(0)
}
