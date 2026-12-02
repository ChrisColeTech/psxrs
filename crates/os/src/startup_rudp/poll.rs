//! libSceRudp's poll objects: a poll holds contexts and the events asked of each. No
//! connection ever has an event, so a wait runs out its timeout and reports none; it ends
//! early when the library ends.
//!
//! reference-matched: rps5e `ps5hle/src/rudp.rs:110-118` (codes, 4,096 polls, the 8-byte
//! event record, operations 1 add, 2 modify, 3 remove), `:140-162` (create: ids from 1
//! counting up), `:180-217` (control and its check order), `:219-251` (wait).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::startup_rudp::{INVALID_ARGUMENT, INVALID_CONTEXT_ID, MEMORY, NOT_INITIALIZED};
use crate::startup_rudp::{LIB, Shared, lock};
use crate::{Args, Registry, RegistryError, Value};

const INVALID_POLL_ID: u64 = 0x8077_001f;
const TOO_MANY_CONTEXTS: u64 = 0x8077_0020;
const POLLS: usize = 4096;
const EVENT_BYTES: u64 = 8;
const ADD: u32 = 1;
const MODIFY: u32 = 2;
const REMOVE: u32 = 3;
/// A timeout past this many microseconds never runs out.
const UNBOUNDED: u64 = i64::MAX as u64 / 2000;

struct Poll {
    capacity: u32,
    /// The events asked of each context.
    events: BTreeMap<u32, u16>,
}

#[derive(Default)]
pub(crate) struct Polls {
    next: u32,
    polls: BTreeMap<u32, Poll>,
    /// Counts the library's ends: a wait that sees it change answers `NOT_INITIALIZED`.
    pub(crate) ended: u64,
}

impl Polls {
    /// Drops a terminated context from every poll.
    pub(crate) fn forget(&mut self, context: u32) {
        for poll in self.polls.values_mut() {
            poll.events.remove(&context);
        }
    }
}

fn create(args: &dyn Args, rudp: &Shared) -> u64 {
    let size = args.integer(0).unwrap_or(0);
    let mut rudp = lock(rudp);
    if !rudp.initialized {
        return NOT_INITIALIZED;
    }
    if size == 0 || size > u64::from(u32::MAX) {
        return INVALID_ARGUMENT;
    }
    let polls = &mut rudp.polls;
    if polls.polls.len() >= POLLS {
        return MEMORY;
    }
    let id = loop {
        polls.next = if polls.next >= i32::MAX as u32 {
            1
        } else {
            polls.next + 1
        };
        if !polls.polls.contains_key(&polls.next) {
            break polls.next;
        }
    };
    let poll = Poll {
        capacity: size as u32,
        events: BTreeMap::new(),
    };
    polls.polls.insert(id, poll);
    u64::from(id)
}

fn control(args: &dyn Args, rudp: &Shared) -> u64 {
    let field = |index: usize| args.integer(index).unwrap_or(0) as u32;
    let (id, operation, context, events) = (field(0), field(1), field(2), field(3) as u16);
    let mut rudp = lock(rudp);
    if !rudp.initialized {
        return NOT_INITIALIZED;
    }
    let negative = |value: u32| value > i32::MAX as u32;
    if negative(id) || negative(context) || !(ADD..=REMOVE).contains(&operation) {
        return INVALID_ARGUMENT;
    }
    let live = rudp.contexts.contains_key(&context);
    let Some(poll) = rudp.polls.polls.get_mut(&id) else {
        return INVALID_POLL_ID;
    };
    if !live {
        return INVALID_CONTEXT_ID;
    }
    let listed = poll.events.contains_key(&context);
    match operation {
        ADD if poll.events.len() >= poll.capacity as usize => return TOO_MANY_CONTEXTS,
        ADD if listed => return INVALID_CONTEXT_ID,
        MODIFY | REMOVE if !listed => return INVALID_CONTEXT_ID,
        REMOVE => {
            poll.events.remove(&context);
        }
        _ => {
            poll.events.insert(context, events);
        }
    }
    0
}

fn wait(
    args: &dyn Args,
    shared: &Shared,
    lifecycle: &crate::registry::lifecycle::Lifecycle,
) -> Result<u64, RegistryError> {
    let id = args.integer(0).unwrap_or(0) as u32;
    let events = args.integer(1).unwrap_or(0);
    let length = args.integer(2).unwrap_or(0);
    let timeout = args.integer(3).unwrap_or(0);
    let mut rudp = lock(shared);
    if !rudp.initialized {
        return Ok(NOT_INITIALIZED);
    }
    let sized = length != 0 && length <= u64::from(u32::MAX);
    // The event list is checked at its first and last records.
    let mut record = [0u8; EVENT_BYTES as usize];
    let last = events.wrapping_add(length.wrapping_sub(1).wrapping_mul(EVENT_BYTES));
    let readable = sized
        && args.read_memory(events, &mut record).is_ok()
        && args.read_memory(last, &mut record).is_ok();
    if id > i32::MAX as u32 || events == 0 || !readable {
        return Ok(INVALID_ARGUMENT);
    }
    if !rudp.polls.polls.contains_key(&id) {
        return Ok(INVALID_POLL_ID);
    }
    let ended = rudp.polls.ended;
    let deadline = (timeout <= UNBOUNDED).then(|| Instant::now() + Duration::from_micros(timeout));
    loop {
        lifecycle.check_running("sceRudpPollWait")?;
        if rudp.polls.ended != ended {
            return Ok(NOT_INITIALIZED);
        }
        let left = match deadline {
            Some(deadline) => deadline.saturating_duration_since(Instant::now()),
            None => Duration::from_secs(1),
        };
        if left.is_zero() {
            return Ok(0);
        }
        rudp = lifecycle.wait(&shared.1, rudp, Some(left), "sceRudpPollWait")?;
    }
}

pub(crate) fn register(registry: &mut Registry, rudp: Shared) -> Result<(), RegistryError> {
    type Call = fn(&dyn Args, &Shared) -> u64;
    let calls: [(&str, &str, usize, Call); 2] = [
        ("MVbmLASjn5M", "sceRudpPollCreate", 1, create),
        ("haMpc7TFx0A", "sceRudpPollControl", 4, control),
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
    let lifecycle = registry.lifecycle();
    registry.register_with_arity(
        LIB,
        "M6ggviwXpLs",
        "sceRudpPollWait",
        4,
        Arc::new(move |args| wait(args, &rudp, &lifecycle).map(Value::Integer)),
    )
}
