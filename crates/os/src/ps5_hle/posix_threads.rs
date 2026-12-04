//! The POSIX thread names a PS5 title's eboot imports from `libScePosix`, beyond the ones
//! `startup_posix.rs` carries for PS4 titles. Each runs the registered `sce` function; where that
//! returns `0x80020000 | errno`, the pthread form returns the errno itself. `pthread_create` has
//! no name argument: what its caller left in the fifth register is not a name, so the thread is
//! created without one. `pthread_equal` and `pthread_yield` return what the `sce` form does.
//! reference-matched: shadPS4Plus `kernel/threads/pthread.cpp`, `threads/condvar.cpp` (each
//! POSIX NID is the same body as the `sce` one); names byte-equal in rps5e
//! `merged_exports.tsv`.

use std::sync::Arc;

use crate::ps5_args::Rearranged;
use crate::{Args, HostFunction, Registry, RegistryError, Value};

const KERNEL: &str = "libkernel";
const POSIX: &str = "libScePosix";
const CREATE: &str = "6UgtwV+0zb4";
const SCE_ERROR: u64 = 0x8002_0000;
const SCE_ERROR_MASK: u64 = 0xffff_0000;

/// (POSIX NID, POSIX name, the libkernel NID whose work it is).
pub(crate) const ALIASES: [(&str, &str, &str); 10] = [
    ("+U1R4WtXvoc", "pthread_detach", "4qGrR6eoP9Y"),
    ("0TyVk4MSLt0", "pthread_cond_init", "2Tb92quprl0"),
    ("2MOy+rUfuhQ", "pthread_cond_signal", "kDh-NfxgMtE"),
    ("RXXqi4CtF8w", "pthread_cond_destroy", "g+PZd2hiacg"),
    ("mKoTx03HRWA", "pthread_condattr_init", "m5-2bsNfv7s"),
    ("dJcuQVn6-Iw", "pthread_condattr_destroy", "waPcxYiR3WA"),
    ("7Xl257M4VNI", "pthread_equal", "3PtV6p3QNX4"),
    ("B5GmVDKwpn0", "pthread_yield", "T72hz6ffq08"),
    ("FJrT5LuUBAU", "pthread_exit", "3kg7rT0NQIs"),
    ("OxhIB8LB-PQ", "pthread_create", CREATE),
];

/// Call after the thread and condition families are registered.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for (nid, name, kernel) in ALIASES {
        let inner = registry.function(KERNEL, kernel).ok_or_else(|| {
            let missing = format!("{KERNEL}:{kernel} missing");
            RegistryError::new("libScePosix alias", name, missing)
        })?;
        for library in [KERNEL, POSIX] {
            if !registry.contains(library, nid) {
                let function = errno_form(Arc::clone(&inner), kernel == CREATE);
                registry.register(library, nid, name, function)?;
            }
        }
    }
    Ok(())
}

fn errno_form(inner: HostFunction, unnamed: bool) -> HostFunction {
    Arc::new(move |args: &dyn Args| {
        let result = if unnamed {
            let value = |index| args.integer(index).unwrap_or(0);
            inner(&Rearranged {
                caller: args,
                integers: [value(0), value(1), value(2), value(3), 0, 0],
            })?
        } else {
            inner(args)?
        };
        Ok(match result {
            Value::Integer(value) if value & SCE_ERROR_MASK == SCE_ERROR => {
                Value::Integer(value & !SCE_ERROR_MASK)
            }
            other => other,
        })
    })
}
