//! `libScePosix`: the POSIX names of libkernel's thread and clock calls. The console runs the same
//! work for both names; the `sce` form returns `0x80020000 | errno`, the pthread form returns the
//! errno itself, and `clock_gettime` returns -1 and sets the thread's errno. Each entry here runs
//! the registered `sce` function and converts its result.
//! reference-matched: shadPS4Plus `kernel/threads/mutex.cpp:427-446`, `threads/pthread.cpp`,
//! `threads/pthread_attr.cpp` (each POSIX NID registered for both libraries), `time.cpp:117-121,
//! 288-291,540-541`, `kernel.cpp` (`ErrnoToSceKernelError` = `0x80020000 | errno`); names
//! byte-equal in rps5e `merged_exports.tsv`.

use std::sync::Arc;

use crate::{Args, HostFunction, Registry, RegistryError, Value};

const POSIX: &str = "libScePosix";
const KERNEL: &str = "libkernel";
const SCE_ERROR: u64 = 0x8002_0000;
const SCE_ERROR_MASK: u64 = 0xffff_0000;
/// errno sits at the thread pointer + 0x30, the address `__error` returns (`startup_tls.rs`).
const ERRNO_OFFSET: u64 = 0x30;

/// How the `sce` result becomes the POSIX one.
#[derive(Clone, Copy)]
pub(crate) enum Form {
    /// pthread calls: the errno itself.
    Errno,
    /// A value, not a status (`pthread_self`).
    Value,
    /// -1 with the thread's errno set.
    MinusOne,
}

/// (POSIX NID, POSIX name, libkernel NID it shares its work with, result form).
pub(crate) const ALIASES: &[(&str, &str, &str, Form)] = &[
    (
        "7H0iTOciTLo",
        "pthread_mutex_lock",
        "9UK1vLZQft4",
        Form::Errno,
    ),
    (
        "2Z+PpY6CaJg",
        "pthread_mutex_unlock",
        "tn3VlD0hG60",
        Form::Errno,
    ),
    (
        "K-jXhbt2gn4",
        "pthread_mutex_trylock",
        "upoVrzMHFeE",
        Form::Errno,
    ),
    (
        "ttHNfU+qDBU",
        "pthread_mutex_init",
        "cmo1RIYva9o",
        Form::Errno,
    ),
    (
        "ltCfaGr2JGE",
        "pthread_mutex_destroy",
        "2Of0f+3mhhE",
        Form::Errno,
    ),
    (
        "dQHWEsJtoE4",
        "pthread_mutexattr_init",
        "F8bUHwAG284",
        Form::Errno,
    ),
    (
        "HF7lK46xzjY",
        "pthread_mutexattr_destroy",
        "smWEktiyyG0",
        Form::Errno,
    ),
    (
        "mDmgMOGVUqg",
        "pthread_mutexattr_settype",
        "iMp8QpE+XO4",
        Form::Errno,
    ),
    (
        "wtkt-teR1so",
        "pthread_attr_init",
        "nsYoNRywwNg",
        Form::Errno,
    ),
    (
        "zHchY8ft5pk",
        "pthread_attr_destroy",
        "62KCwEMmzcM",
        Form::Errno,
    ),
    (
        "2Q0z6rnBrTE",
        "pthread_attr_setstacksize",
        "UTXzJbWhhTE",
        Form::Errno,
    ),
    (
        "E+tyo3lp5Lw",
        "pthread_attr_setdetachstate",
        "-Wreprtu0Qs",
        Form::Errno,
    ),
    (
        "Jmi+9w9u0E4",
        "pthread_create_name_np",
        "6UgtwV+0zb4",
        Form::Errno,
    ),
    ("h9CcP3J0oVM", "pthread_join", "onNY9Byn-W8", Form::Errno),
    ("EotR8a3ASf4", "pthread_self", "aI+OeCz8xrQ", Form::Value),
    (
        "mkx2fVhNMsg",
        "pthread_cond_broadcast",
        "JGgj7Uvrl+A",
        Form::Errno,
    ),
    (
        "Op8TBGY5KHg",
        "pthread_cond_wait",
        "WKAXJ4XBPQ4",
        Form::Errno,
    ),
    (
        "EgmLo6EWgso",
        "pthread_rwlock_unlock",
        "+L98PIbGttk",
        Form::Errno,
    ),
    (
        "iGjsr1WAtI0",
        "pthread_rwlock_rdlock",
        "Ox9i0c7L5w0",
        Form::Errno,
    ),
    (
        "sIlRvQqsN2Y",
        "pthread_rwlock_wrlock",
        "mqdNorrB+gI",
        Form::Errno,
    ),
    (
        "lLMT9vJAck0",
        "clock_gettime",
        "QBi7HCK03hw",
        Form::MinusOne,
    ),
];

/// Registers every alias whose libkernel function is registered; call after libkernel's.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for &(nid, name, kernel, form) in ALIASES {
        let inner = registry.function(KERNEL, kernel).ok_or_else(|| {
            RegistryError::new(
                "libScePosix alias",
                name,
                format!("libkernel:{kernel} missing"),
            )
        })?;
        // The console exports each POSIX NID from both libraries (Neptunia x Senran Kagura imports
        // `pthread_mutex_lock` from libkernel, inFAMOUS from libScePosix).
        for library in [POSIX, KERNEL] {
            if !registry.contains(library, nid) {
                registry.register(library, nid, name, wrap(Arc::clone(&inner), form))?;
            }
        }
    }
    Ok(())
}

pub(crate) fn wrap(inner: HostFunction, form: Form) -> HostFunction {
    Arc::new(move |args: &dyn Args| {
        let result = inner(args)?;
        let Value::Integer(value) = result else {
            return Ok(result);
        };
        let errno = (value & SCE_ERROR_MASK == SCE_ERROR).then_some(value & !SCE_ERROR_MASK);
        match (form, errno) {
            (Form::Value, _) | (_, None) => Ok(Value::Integer(value)),
            (Form::Errno, Some(errno)) => Ok(Value::Integer(errno)),
            (Form::MinusOne, Some(errno)) => {
                let tcb = args.thread_pointer().ok_or_else(|| {
                    RegistryError::new("libScePosix", "errno", "thread pointer not initialized")
                })?;
                args.write_memory(tcb + ERRNO_OFFSET, &(errno as u32).to_le_bytes())?;
                Ok(Value::Integer(u64::MAX))
            }
        }
    })
}
