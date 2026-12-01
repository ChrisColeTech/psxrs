//! libSceSsl contexts: `sceSslInit` makes one, `sceSslTerm` ends it, and libSceHttp checks
//! the one it is given. No connection is ever made on a console that is offline, so a
//! context is kept for its id and its pool size.
//!
//! reference-matched: rps5e `ps5hle/src/ssl.rs:46-48, 75-76` (codes; ids are `0x20000`
//! plus a slot; 32 contexts), `:343-349` (which ids name a slot), `:388-404` (a pool of no
//! bytes is the kernel's `EINVAL`; slots are handed out in rotation, so an ended context's
//! id is not the next one made), `:409-420` (term).

use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceSsl";
const KERNEL_INVALID: u64 = 0x8002_0016;
const INVALID_ID: u64 = 0x8095_f006;
const OUT_OF_SIZE: u64 = 0x8095_f008;
const CONTEXTS: usize = 32;
const ID_KIND: u32 = 2 << 16;

/// The pool size of each live context by slot, and the slot the next search starts at.
#[derive(Default)]
pub(crate) struct Ssl {
    contexts: [Option<u64>; CONTEXTS],
    next: usize,
}

pub(crate) type Shared = Arc<Mutex<Ssl>>;

impl Ssl {
    fn slot(&mut self, id: u64) -> Option<&mut Option<u64>> {
        let id = id as u32;
        if id & !0xffff != ID_KIND {
            return None;
        }
        self.contexts.get_mut((id & 0xffff) as usize)
    }

    /// Whether `id` names a live context.
    pub(crate) fn lives(&mut self, id: u64) -> bool {
        self.slot(id).is_some_and(|slot| slot.is_some())
    }

    fn create(&mut self, pool_size: u64) -> u64 {
        let free = (0..CONTEXTS)
            .map(|step| (self.next + step) % CONTEXTS)
            .find(|slot| self.contexts[*slot].is_none());
        let Some(slot) = free else {
            return OUT_OF_SIZE;
        };
        self.contexts[slot] = Some(pool_size);
        self.next = (slot + 1) % CONTEXTS;
        u64::from(ID_KIND) | slot as u64
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<Shared, RegistryError> {
    let ssl = Shared::default();
    let shared = Arc::clone(&ssl);
    registry.register_with_arity(
        LIB,
        "hdpVEUDFW3s",
        "sceSslInit",
        1,
        Arc::new(move |args| {
            let pool_size = args.integer(0).unwrap_or(0);
            if pool_size == 0 {
                return Ok(Value::Integer(KERNEL_INVALID));
            }
            Ok(Value::Integer(lock(&shared).create(pool_size)))
        }),
    )?;
    let shared = Arc::clone(&ssl);
    registry.register_with_arity(
        LIB,
        "0K1yQ6Lv-Yc",
        "sceSslTerm",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let ended = lock(&shared).slot(id).and_then(Option::take);
            Ok(Value::Integer(if ended.is_some() { 0 } else { INVALID_ID }))
        }),
    )?;
    Ok(ssl)
}

/// The table holds whole entries under any panic: every change is one slot assignment.
pub(crate) fn lock(ssl: &Shared) -> MutexGuard<'_, Ssl> {
    match ssl.lock() {
        Ok(ssl) => ssl,
        Err(poisoned) => poisoned.into_inner(),
    }
}
