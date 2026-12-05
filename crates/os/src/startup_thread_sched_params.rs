//! A live thread's scheduling policy and priority: `scePthreadGetschedparam` and
//! `scePthreadSetschedparam`, and their POSIX names (`pthread_getschedparam`,
//! `pthread_setschedparam`, which return the errno itself), exported from both libraries as
//! the console does. The values are the thread's record (`startup_thread_records.rs`), the
//! same `scePthreadGetprio` reads; the calling thread without one starts from the defaults.
//! Host threads keep the host scheduler's priority.
//! reference-matched: shadPS4Plus `kernel/threads/pthread.cpp:415-466` (EINVAL for a null
//! pointer, ESRCH for a thread that is not running, the policy and priority taken as given),
//! `:657-658,676-677` (the NIDs; the `sce` forms are `ORBIS()` of the POSIX ones).

use std::sync::Arc;

use crate::startup_posix::{Form, wrap};
use crate::startup_thread_records::ThreadRecords;
use crate::{Args, HostFunction, Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const NO_SUCH_THREAD: u64 = 0x8002_0003;
const KERNEL: &str = "libkernel";
const POSIX: &str = "libScePosix";

type Call = fn(&dyn Args, &ThreadRecords) -> Result<u64, RegistryError>;

pub(crate) fn register(
    registry: &mut Registry,
    records: &ThreadRecords,
) -> Result<(), RegistryError> {
    let calls: [(&str, &str, &str, &str, Call); 2] = [
        (
            "P41kTWUS3EI",
            "scePthreadGetschedparam",
            "FIs3-UQT9sg",
            "pthread_getschedparam",
            get,
        ),
        (
            "oIRFTjoILbg",
            "scePthreadSetschedparam",
            "Xs9hdiD7sAA",
            "pthread_setschedparam",
            set,
        ),
    ];
    for (nid, name, posix_nid, posix_name, call) in calls {
        let records = records.clone();
        let function: HostFunction =
            Arc::new(move |args: &dyn Args| call(args, &records).map(Value::Integer));
        registry.register(KERNEL, nid, name, Arc::clone(&function))?;
        let posix = wrap(function, Form::Errno);
        for library in [POSIX, KERNEL] {
            registry.register(library, posix_nid, posix_name, Arc::clone(&posix))?;
        }
    }
    Ok(())
}

/// `(thread, int *policy, struct sched_param *param)`.
fn get(args: &dyn Args, records: &ThreadRecords) -> Result<u64, RegistryError> {
    let (thread, policy, param) = (arg(args, 0), arg(args, 1), arg(args, 2));
    if policy == 0 || param == 0 {
        return Ok(INVALID);
    }
    let Some(record) = records.update(args, thread, |_| ())? else {
        return Ok(NO_SUCH_THREAD);
    };
    args.write_memory(policy, &record.policy.to_le_bytes())?;
    args.write_memory(param, &record.priority.to_le_bytes())?;
    Ok(0)
}

/// `(thread, int policy, const struct sched_param *param)`.
fn set(args: &dyn Args, records: &ThreadRecords) -> Result<u64, RegistryError> {
    let (thread, policy, param) = (arg(args, 0), arg(args, 1), arg(args, 2));
    if thread == 0 || param == 0 {
        return Ok(INVALID);
    }
    let mut priority = [0; 4];
    args.read_memory(param, &mut priority)?;
    let found = records.update(args, thread, |record| {
        record.policy = policy as u32;
        record.priority = i32::from_le_bytes(priority);
    })?;
    Ok(if found.is_some() { 0 } else { NO_SUCH_THREAD })
}

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}
