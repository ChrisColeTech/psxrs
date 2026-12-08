//! libSceHttp's objects on a console that is offline: contexts, templates, connections and
//! requests, each with an id that names its kind. A request that is sent times out, and the
//! response calls report that result. What a title sets on an object and no call here
//! reads back (the user agent, the server, the method) is checked and not kept.
//!
//! reference-matched: rps5e `ps5hle/src/http.rs:32-45` (codes), `:62-78` (ids: the kind
//! in the upper half, 1 context, 3 template, 4 connection, 5 request, and the slot in the
//! lower; 32 contexts, 65,536 objects of a kind), `:260-282` (lowest free slot),
//! `:204-212, 835-871` (a request's result before and after a send).

use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) const OUT_OF_MEMORY: u64 = 0x8043_1022;
pub(crate) const BEFORE_SEND: u64 = 0x8043_1065;
pub(crate) const TIMEOUT: u64 = 0x8043_1068;
pub(crate) const UNKNOWN_METHOD: u64 = 0x8043_106b;
pub(crate) const INVALID_ID: u64 = 0x8043_1100;
pub(crate) const INVALID_VALUE: u64 = 0x8043_11fe;
pub(crate) const INVALID_URL: u64 = 0x8043_3060;
pub(crate) const FAULT: u64 = 0x8002_000e;
const CONTEXTS: usize = 32;
const OBJECTS: usize = 65_536;

/// What an id names; the number is the upper half of the id.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Context = 1,
    Template = 3,
    Connection = 4,
    Request = 5,
}

const KINDS: usize = 4;

impl Kind {
    fn table(self) -> usize {
        match self {
            Kind::Context => 0,
            Kind::Template => 1,
            Kind::Connection => 2,
            Kind::Request => 3,
        }
    }

    fn limit(self) -> usize {
        if self == Kind::Context {
            CONTEXTS
        } else {
            OBJECTS
        }
    }
}

/// One live object. Only a request changes: it is sent, and a sent request has timed out.
#[derive(Clone, Copy, Default)]
pub(crate) struct Object {
    pub(crate) sent: bool,
}

impl Object {
    /// What the response calls answer for a request.
    pub(crate) fn result(self) -> u64 {
        if self.sent { TIMEOUT } else { BEFORE_SEND }
    }
}

/// The objects of each kind, by slot.
#[derive(Default)]
pub(crate) struct Http([Vec<Option<Object>>; KINDS]);

pub(crate) type Shared = Arc<Mutex<Http>>;

impl Http {
    /// The live object `id` names when it is of `kind`. Ids are 32-bit: the kind in the
    /// upper half, the slot in the lower.
    pub(crate) fn object(&mut self, kind: Kind, id: u64) -> Option<&mut Object> {
        let id = id as u32;
        if id >> 16 != kind as u32 {
            return None;
        }
        self.0[kind.table()]
            .get_mut((id & 0xffff) as usize)?
            .as_mut()
    }

    /// The live object `id` names whatever its kind; none when no object of that kind is at
    /// that slot.
    pub(crate) fn any(&mut self, id: u64) -> Option<&mut Object> {
        let kind = match (id as u32) >> 16 {
            1 => Kind::Context,
            3 => Kind::Template,
            4 => Kind::Connection,
            5 => Kind::Request,
            _ => return None,
        };
        self.object(kind, id)
    }

    /// A new object in the lowest free slot of its kind; its id, or `OUT_OF_MEMORY` when
    /// the table is full.
    pub(crate) fn create(&mut self, kind: Kind) -> u64 {
        let slots = &mut self.0[kind.table()];
        let index = match slots.iter().position(Option::is_none) {
            Some(index) => index,
            None if slots.len() >= kind.limit() => return OUT_OF_MEMORY,
            None => {
                slots.push(None);
                slots.len() - 1
            }
        };
        slots[index] = Some(Object::default());
        ((kind as u64) << 16) | index as u64
    }

    /// Removes the object `id` names; `INVALID_ID` when there is none of that kind. With
    /// the last context every other object goes too.
    pub(crate) fn delete(&mut self, kind: Kind, id: u64) -> u64 {
        if self.object(kind, id).is_none() {
            return INVALID_ID;
        }
        self.0[kind.table()][(id & 0xffff) as usize] = None;
        if kind == Kind::Context && self.0[kind.table()].iter().all(Option::is_none) {
            self.0.iter_mut().for_each(Vec::clear);
        }
        0
    }
}

/// The tables hold whole entries under any panic: every change is one slot assignment.
pub(crate) fn lock(http: &Shared) -> MutexGuard<'_, Http> {
    match http.lock() {
        Ok(http) => http,
        Err(poisoned) => poisoned.into_inner(),
    }
}
