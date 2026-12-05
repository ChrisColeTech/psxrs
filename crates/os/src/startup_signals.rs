//! Signal sets and per-thread signal masks: `sigemptyset`, `sigfillset`, `sigaddset`, `sigdelset`,
//! `sigismember` (FreeBSD `sigset_t`, four 32-bit words, 128 signals) and `sigprocmask`,
//! `_sigprocmask`, `pthread_sigmask` (how: 1 block, 2 unblock, 3 set), and `signal`'s handler
//! table. The set functions return 0
//! or -1 with `errno` (at TCB+0x30, as `__error` reports); the mask functions return the errno.
//! reference-matched: PS4Recomp `pkg/runtime/kernel/threading/ps4_signals.c:138-149,568-603,
//! 662-690` and `ps4_threading.h:69` (`PS4_NSIG` 128).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const LIBKERNEL: &str = "libkernel";
const EINVAL: u32 = 22;
const SIGNALS: u64 = 128;
type Set = [u32; 4];

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let fill = |value: u32| {
        move |args: &dyn Args| -> Result<Value, RegistryError> {
            let set = args.integer(0).unwrap_or(0);
            if set == 0 {
                return failure(args);
            }
            write_set(args, set, &[value; 4])?;
            Ok(Value::Integer(0))
        }
    };
    registry.register(LIBKERNEL, "+F7C-hdk7+E", "sigemptyset", Arc::new(fill(0)))?;
    registry.register(
        LIBKERNEL,
        "VkTAsrZDcJ0",
        "sigfillset",
        Arc::new(fill(u32::MAX)),
    )?;
    for (nid, name, add) in [
        ("JUimFtKe0Kc", "sigaddset", true),
        ("Nd-u09VFSCA", "sigdelset", false),
    ] {
        registry.register(
            LIBKERNEL,
            nid,
            name,
            Arc::new(move |args| {
                let Some((set, word, bit)) = member(args)? else {
                    return failure(args);
                };
                let mut value = read_set(args, set)?;
                value[word] = if add {
                    value[word] | bit
                } else {
                    value[word] & !bit
                };
                write_set(args, set, &value)?;
                Ok(Value::Integer(0))
            }),
        )?;
    }
    registry.register(
        LIBKERNEL,
        "JnNl8Xr-z4Y",
        "sigismember",
        Arc::new(|args| {
            let Some((set, word, bit)) = member(args)? else {
                return failure(args);
            };
            Ok(Value::Integer(u64::from(
                read_set(args, set)?[word] & bit != 0,
            )))
        }),
    )?;
    let masks: Arc<Mutex<BTreeMap<u64, Set>>> = Arc::default();
    for (nid, name) in [
        ("aPcyptbOiZs", "sigprocmask"),
        ("6xVpy0Fdq+I", "_sigprocmask"),
        ("JZKw5+Wrnaw", "pthread_sigmask"),
    ] {
        let masks = Arc::clone(&masks);
        registry.register(
            LIBKERNEL,
            nid,
            name,
            Arc::new(move |args| mask(args, &masks, name)),
        )?;
    }
    // `signal(sig, handler)`: the previous handler (`SIG_DFL`, 0, at first); a signal outside
    // 1..=128, or SIGKILL (9) or SIGSTOP (17), is `SIG_ERR` (-1) with EINVAL (FreeBSD
    // `signal(3)`, `sigaction(2)`). psxrs raises no signal, so a handler is kept, never run.
    let handlers: Arc<Mutex<BTreeMap<u64, u64>>> = Arc::default();
    registry.register(
        LIBKERNEL,
        "VADc3MNQ3cM",
        "signal",
        Arc::new(move |args| {
            let signal = args.integer(0).unwrap_or(0) & 0xffff_ffff;
            if signal == 0 || signal > SIGNALS || signal == 9 || signal == 17 {
                return failure(args);
            }
            let handler = args.integer(1).unwrap_or(0);
            let mut handlers = handlers
                .lock()
                .map_err(|_| RegistryError::new("signal", "state", "lock poisoned"))?;
            Ok(Value::Integer(
                handlers.insert(signal, handler).unwrap_or(0),
            ))
        }),
    )
}

fn mask(
    args: &dyn Args,
    masks: &Mutex<BTreeMap<u64, Set>>,
    name: &'static str,
) -> Result<Value, RegistryError> {
    let how = args.integer(0).unwrap_or(0);
    let (set, old_out) = (args.integer(1).unwrap_or(0), args.integer(2).unwrap_or(0));
    let thread = crate::startup_sync::current_thread(args)?;
    let mut masks = masks
        .lock()
        .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))?;
    let old = masks.get(&thread).copied().unwrap_or_default();
    let next = if set == 0 {
        old
    } else {
        let set = read_set(args, set)?;
        let mut next = old;
        for word in 0..4 {
            next[word] = match how {
                1 => old[word] | set[word],
                2 => old[word] & !set[word],
                3 => set[word],
                _ => return Ok(Value::Integer(u64::from(EINVAL))),
            };
        }
        next
    };
    if old_out != 0 {
        write_set(args, old_out, &old)?;
    }
    masks.insert(thread, next);
    Ok(Value::Integer(0))
}

/// The set address, word and bit a `(set, signal)` call names; `None` for a null set or a signal
/// outside 1..=128.
fn member(args: &dyn Args) -> Result<Option<(u64, usize, u32)>, RegistryError> {
    let set = args.integer(0).unwrap_or(0);
    let signal = args.integer(1).unwrap_or(0) & 0xffff_ffff;
    if set == 0 || signal == 0 || signal > SIGNALS {
        return Ok(None);
    }
    let index = signal - 1;
    Ok(Some((set, (index >> 5) as usize, 1u32 << (index & 31))))
}

fn failure(args: &dyn Args) -> Result<Value, RegistryError> {
    if let Some(tcb) = args.thread_pointer() {
        args.write_memory(tcb + 0x30, &EINVAL.to_le_bytes())?;
    }
    Ok(Value::Integer(u64::MAX))
}

fn read_set(args: &dyn Args, address: u64) -> Result<Set, RegistryError> {
    let mut bytes = [0u8; 16];
    args.read_memory(address, &mut bytes)?;
    let mut set = [0u32; 4];
    for (word, chunk) in set.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *word = u32::from_le_bytes(*chunk);
    }
    Ok(set)
}

fn write_set(args: &dyn Args, address: u64, set: &Set) -> Result<(), RegistryError> {
    let mut bytes = [0u8; 16];
    for (chunk, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(set) {
        *chunk = word.to_le_bytes();
    }
    args.write_memory(address, &bytes)
}
