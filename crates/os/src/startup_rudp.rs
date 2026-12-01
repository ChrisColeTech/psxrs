//! libSceRudp (reliable UDP) on a console with no network: the library starts and ends,
//! contexts are objects with ids, options and a binding, and no connection is ever made:
//! initiating one is refused and a transfer reports a reset connection.
//!
//! reference-matched: rps5e `ps5hle/src/rudp.rs:24-75` (codes; the sixteen option values a
//! context starts with; the 0xF8-byte status with the context count at 0x64), `:253-303`
//! (init, recorded there as measured on a console: the pool checks; end; the I/O thread;
//! flush), `:326-346` (status), `:348-419` (contexts: ids from 0 counting up, terminate,
//! bind, packets to read, readable and writable sizes), `:421-496` (options 1 to 19 of four
//! bytes, 12 to 14 unreadable; initiate; context status; read and write). The polls are in
//! `startup_rudp_poll.rs`.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value};

pub(crate) const LIB: &str = "libSceRudp";
pub(crate) const NOT_INITIALIZED: u64 = 0x8077_0001;
const ALREADY_INITIALIZED: u64 = 0x8077_0002;
pub(crate) const INVALID_CONTEXT_ID: u64 = 0x8077_0003;
pub(crate) const INVALID_ARGUMENT: u64 = 0x8077_0004;
pub(crate) const MEMORY: u64 = 0x8077_0007;
const POOL_MINIMUM: i32 = 0xc58;
/// Maximum payload, send and receive buffers, no-delay, delivery- and order-critical,
/// non-blocking, stream, connection, close-wait and aggregation timeouts; the read, write
/// and flush timeouts and the keep-alive pair are 0.
const DEFAULTS: [(u32, u32); 11] = [
    (1, 1346),
    (2, 65536),
    (3, 65536),
    (4, 0),
    (5, 1),
    (6, 1),
    (7, 1),
    (8, 0),
    (9, 60000),
    (10, 0),
    (11, 30),
];
const ZERO_DEFAULTS: std::ops::RangeInclusive<u32> = 15..=19;

#[derive(Default)]
pub(crate) struct Rudp {
    pub(crate) initialized: bool,
    next: u32,
    /// Each live context's options by id.
    pub(crate) contexts: BTreeMap<u32, BTreeMap<u32, u32>>,
    pub(crate) polls: crate::startup_rudp_poll::Polls,
}

/// The library's state and the signal its poll waits sleep on.
pub(crate) type Shared = Arc<(Mutex<Rudp>, Condvar)>;

impl Rudp {
    /// 0 for a live context of a started library, else why not.
    pub(crate) fn check(&self, context: u64) -> u64 {
        match (
            self.initialized,
            self.contexts.contains_key(&(context as u32)),
        ) {
            (false, _) => NOT_INITIALIZED,
            (true, false) => INVALID_CONTEXT_ID,
            (true, true) => 0,
        }
    }
}

pub(crate) type Call = fn(&dyn Args, &Shared) -> u64;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    use crate::startup_rudp_idle::{idle, initiate, size, status, transfer};
    let rudp = Shared::default();
    let calls: [(&str, &str, usize, Call); 15] = [
        ("amuBfI-AQc4", "sceRudpInit", 2, init),
        ("3hBvwqEwqj8", "sceRudpEnd", 0, end),
        ("6PBNpsgyaxw", "sceRudpEnableInternalIOThread", 2, started),
        ("+BJ9svDmjYs", "sceRudpNetFlush", 0, started),
        // No event ever happens offline, so the handler is never called and is not kept.
        ("SUEVes8gvmw", "sceRudpSetEventHandler", 2, |_, _| 0),
        ("i3STzxuwPx0", "sceRudpGetStatus", 2, status),
        ("CAbbX6BuQZ0", "sceRudpCreateContext", 3, create),
        ("OMYRTU0uc4w", "sceRudpTerminate", 1, terminate),
        ("l4SLBpKUDK4", "sceRudpBind", 4, idle),
        ("szEVu+edXV4", "sceRudpInitiate", 4, initiate),
        ("KaPL3fbTLCA", "sceRudpWrite", 4, transfer),
        ("rZqWV3eXgOA", "sceRudpRead", 5, transfer),
        ("Px0miD2LuW0", "sceRudpGetNumberOfPacketsToRead", 1, idle),
        ("fRc1ahQppR4", "sceRudpGetSizeWritable", 1, size),
        ("sAZqO2+5Qqo", "sceRudpGetSizeReadable", 1, size),
    ];
    for (nid, name, arity, call) in calls {
        let shared = Arc::clone(&rudp);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            arity,
            Arc::new(move |args| Ok(Value::Integer(call(args, &shared)))),
        )?;
    }
    crate::startup_rudp_options::register(registry, Arc::clone(&rudp))?;
    crate::startup_rudp_poll::register(registry, rudp)
}

fn init(args: &dyn Args, rudp: &Shared) -> u64 {
    let pool = args.integer(0).unwrap_or(0);
    let size = args.integer(1).unwrap_or(0) as i32;
    let mut rudp = lock(rudp);
    if rudp.initialized {
        ALREADY_INITIALIZED
    } else if pool == 0 || size <= 0 {
        INVALID_ARGUMENT
    } else if size < POOL_MINIMUM || !pool.is_multiple_of(8) {
        MEMORY
    } else {
        // Nothing is ever allocated from the pool: no connection exists to buffer for.
        rudp.initialized = true;
        0
    }
}

fn end(_: &dyn Args, shared: &Shared) -> u64 {
    let mut rudp = lock(shared);
    if !rudp.initialized {
        return NOT_INITIALIZED;
    }
    // Context ids go on counting across an end, as in the reference.
    let (ended, next) = (rudp.polls.ended + 1, rudp.next);
    *rudp = Rudp::default();
    (rudp.polls.ended, rudp.next) = (ended, next);
    shared.1.notify_all();
    0
}

/// The calls with nothing to do offline beyond needing a started library.
fn started(_: &dyn Args, rudp: &Shared) -> u64 {
    if lock(rudp).initialized {
        0
    } else {
        NOT_INITIALIZED
    }
}

fn create(args: &dyn Args, rudp: &Shared) -> u64 {
    let output = args.integer(2).unwrap_or(0);
    if output == 0 {
        return INVALID_ARGUMENT;
    }
    let mut rudp = lock(rudp);
    if !rudp.initialized {
        return NOT_INITIALIZED;
    }
    let id = rudp.next;
    if args.write_memory(output, &id.to_le_bytes()).is_err() {
        return INVALID_ARGUMENT;
    }
    rudp.next += 1;
    let zeros = ZERO_DEFAULTS.map(|option| (option, 0));
    rudp.contexts
        .insert(id, DEFAULTS.into_iter().chain(zeros).collect());
    0
}

fn terminate(args: &dyn Args, rudp: &Shared) -> u64 {
    let id = args.integer(0).unwrap_or(0) as u32;
    let mut rudp = lock(rudp);
    if !rudp.initialized {
        return NOT_INITIALIZED;
    }
    if rudp.contexts.remove(&id).is_none() {
        return INVALID_CONTEXT_ID;
    }
    rudp.polls.forget(id);
    0
}

pub(crate) fn lock(rudp: &Shared) -> MutexGuard<'_, Rudp> {
    match rudp.0.lock() {
        Ok(rudp) => rudp,
        Err(poisoned) => poisoned.into_inner(),
    }
}
