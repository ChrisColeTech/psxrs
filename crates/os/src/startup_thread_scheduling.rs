//! Scheduling attributes of attribute objects and of live threads: the attribute getters
//! (`scePthreadAttrGetdetachstate`, `...Getstacksize`, `...Getschedparam`), the policy and CPU mask
//! setters (`scePthreadAttrSetschedpolicy`, `...Setaffinity`), and a live thread's priority and
//! mask (`scePthreadGetprio`/`Setprio`, `scePthreadGetaffinity`/`Setaffinity`), plus
//! `scePthreadGetthreadid`. A live thread's values are its record (`startup_thread_records.rs`);
//! the calling thread without one (main) starts from the defaults. The values are what the guest
//! reads back; host threads keep the host scheduler's priority and CPU placement.
//! reference-matched: shadPS4Plus `kernel/threads/pthread_attr.cpp:20-27,48-54,72-78,106-112,
//! 124-133,248-285,320-349` (EINVAL on null pointers or handles, ENOTSUP outside FIFO..RR, the
//! policy's default priority 0x2BC/0x384/0x2BC), `threads/pthread.cpp:310-312,471-498,582-639,
//! 684-691` (ESRCH for a thread that is not running; `ORBIS()` = `0x80020000 | errno`).

use std::sync::Arc;

use crate::startup_attributes::read_pointer;
use crate::startup_sync::current_thread;
use crate::startup_thread_attributes::{ThreadAttribute, ThreadAttributes};
use crate::startup_thread_records::ThreadRecords;
use crate::{Args, Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const NO_SUCH_THREAD: u64 = 0x8002_0003;
const NOT_SUPPORTED: u64 = 0x8002_002d;
/// Default priority per policy (FIFO, other, round-robin).
const POLICY_PRIORITY: [i32; 3] = [0x2bc, 0x384, 0x2bc];

type Reader = fn(&ThreadAttribute) -> (u64, usize);
type Writer = fn(&mut ThreadAttribute, u64) -> bool;

pub(crate) fn register(
    registry: &mut Registry,
    attributes: &ThreadAttributes,
    records: &ThreadRecords,
) -> Result<(), RegistryError> {
    let getters: [(&str, &str, Reader); 4] = [
        // No attribute object carries a stack address (`scePthreadAttrSetstackaddr` is not
        // registered), so it reads as null, the default (FreeBSD `pthread_attr_init(3)`).
        ("Ru36fiTtJzA", "scePthreadAttrGetstackaddr", |_| (0, 8)),
        ("JaRMy+QcpeU", "scePthreadAttrGetdetachstate", |a| {
            (u64::from(a.detached), 4)
        }),
        ("-fA+7ZlGDQs", "scePthreadAttrGetstacksize", |a| {
            (a.stack_size, 8)
        }),
        ("FXPWHNk8Of0", "scePthreadAttrGetschedparam", |a| {
            (a.priority as u32 as u64, 4)
        }),
    ];
    for (nid, name, read) in getters {
        let attributes = attributes.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| attribute_get(args, &attributes, read)),
        )?;
    }
    let setters: [(&str, &str, Writer); 3] = [
        ("4+h9EzwKF4I", "scePthreadAttrSetschedpolicy", set_policy),
        ("3qxgM4ezETA", "scePthreadAttrSetaffinity", |a, mask| {
            a.affinity = mask;
            true
        }),
        // Any size (shadPS4Plus `pthread_attr.cpp:205-211`).
        ("El+cQ20DynU", "scePthreadAttrSetguardsize", |a, size| {
            a.guard_size = size;
            true
        }),
    ];
    for (nid, name, write) in setters {
        let attributes = attributes.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| attribute_set(args, &attributes, write)),
        )?;
    }
    register_live(registry, records)
}

fn set_policy(attribute: &mut ThreadAttribute, policy: u64) -> bool {
    let Some(&priority) = policy
        .checked_sub(1)
        .and_then(|i| POLICY_PRIORITY.get(i as usize))
    else {
        return false;
    };
    attribute.policy = policy as u32;
    attribute.priority = priority;
    true
}

fn attribute_get(
    args: &dyn Args,
    attributes: &ThreadAttributes,
    read: Reader,
) -> Result<Value, RegistryError> {
    let (pointer, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if pointer == 0 || output == 0 {
        return Ok(Value::Integer(INVALID));
    }
    let Some((value, size)) = attributes.update(read_pointer(args, pointer)?, |a| read(a))? else {
        return Ok(Value::Integer(INVALID));
    };
    args.write_memory(output, &value.to_le_bytes()[..size])?;
    Ok(Value::Integer(0))
}

fn attribute_set(
    args: &dyn Args,
    attributes: &ThreadAttributes,
    write: Writer,
) -> Result<Value, RegistryError> {
    let (pointer, value) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if pointer == 0 {
        return Ok(Value::Integer(INVALID));
    }
    Ok(Value::Integer(
        match attributes.update(read_pointer(args, pointer)?, |a| write(a, value))? {
            None => INVALID,
            Some(false) => NOT_SUPPORTED,
            Some(true) => 0,
        },
    ))
}

fn register_live(registry: &mut Registry, records: &ThreadRecords) -> Result<(), RegistryError> {
    let live: [(&str, &str, Reader); 2] = [
        ("1tKyG7RlMJo", "scePthreadGetprio", |a| {
            (a.priority as u32 as u64, 4)
        }),
        ("rcrVFJsQWRY", "scePthreadGetaffinity", |a| (a.affinity, 8)),
    ];
    for (nid, name, read) in live {
        let records = records.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| {
                let (thread, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
                if thread == 0 || output == 0 {
                    return Ok(Value::Integer(INVALID));
                }
                let Some(value) = records.update(args, thread, |_| ())? else {
                    return Ok(Value::Integer(NO_SUCH_THREAD));
                };
                let (bits, size) = read(&value);
                args.write_memory(output, &bits.to_le_bytes()[..size])?;
                Ok(Value::Integer(0))
            }),
        )?;
    }
    let live_set: [(&str, &str, Writer); 2] = [
        ("W0Hpm2X0uPE", "scePthreadSetprio", |a, value| {
            a.priority = value as u32 as i32;
            true
        }),
        ("bt3CTBKmGyI", "scePthreadSetaffinity", |a, value| {
            a.affinity = value;
            true
        }),
    ];
    for (nid, name, write) in live_set {
        let records = records.clone();
        registry.register(
            "libkernel",
            nid,
            name,
            Arc::new(move |args| {
                let (thread, value) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
                if thread == 0 {
                    return Ok(Value::Integer(INVALID));
                }
                let found = records.update(args, thread, |a| {
                    write(a, value);
                })?;
                Ok(Value::Integer(if found.is_some() {
                    0
                } else {
                    NO_SUCH_THREAD
                }))
            }),
        )?;
    }
    registry.register_with_arity(
        "libkernel",
        "EI-5-jlq2dE",
        "scePthreadGetthreadid",
        0,
        Arc::new(|args| Ok(Value::Integer(current_thread(args)?))),
    )
}
