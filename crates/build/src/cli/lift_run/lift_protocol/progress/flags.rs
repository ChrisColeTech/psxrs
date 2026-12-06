//! Long event-flag waits, for a run with `PSXRS_LIFT_PROGRESS`: a `sceKernelWaitEventFlag`
//! that lasted a second or more says its thread, call site, flag, pattern, mode, the timeout
//! left and its answer; from then on every `sceKernelSetEventFlag` of that flag says who set
//! it. A thread whose work starts only when its wait times out is one whose flag nobody sets
//! (GTA VI's AMM submitter in a load).

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use os::{Args, RegistryError, Value};

const LONG: Duration = Duration::from_secs(1);
const LIBKERNEL: &str = "libkernel";
const WAIT: &str = "JTvBflhYazQ";
const SET: &str = "IOnSvHzqu6A";

/// The flags a long wait has used.
static WATCHED: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

/// The line for this call, if it is a long wait or a set of a watched flag.
pub(super) fn line(
    (library, nid): (&str, &str),
    (thread, caller): (u64, u64),
    args: &dyn Args,
    result: &Result<Value, RegistryError>,
    took: Duration,
) -> Option<String> {
    if library != LIBKERNEL {
        return None;
    }
    let argument = |index| args.integer(index).unwrap_or_default();
    let flag = argument(0);
    let mut watched = WATCHED.lock().unwrap_or_else(PoisonError::into_inner);
    match nid {
        WAIT if took >= LONG => {
            watched.get_or_insert_with(HashSet::new).insert(flag);
            let mut left = [0u8; 4];
            let timeout = argument(4);
            let left = match timeout != 0 && args.read_memory(timeout, &mut left).is_ok() {
                true => format!("{} us", u32::from_le_bytes(left)),
                false => "none".to_owned(),
            };
            let answer = match result {
                Ok(Value::Integer(value)) => format!("{value:#x}"),
                other => format!("{other:?}"),
            };
            Some(format!(
                "thread={thread} event flag {flag:#x} waited {} ms from {caller:#x}: pattern \
                 {:#x} mode {:#x}, timeout left {left} -> {answer}",
                took.as_millis(),
                argument(1),
                argument(2)
            ))
        }
        SET if watched.as_ref().is_some_and(|it| it.contains(&flag)) => Some(format!(
            "thread={thread} event flag {flag:#x} set {:#x} from {caller:#x}",
            argument(1)
        )),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../tests/progress_flags.rs"]
mod tests;
