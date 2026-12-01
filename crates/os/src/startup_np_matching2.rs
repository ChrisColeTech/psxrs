//! libSceNpMatching2 on a console that is signed out and offline: the library starts and
//! ends, contexts are objects with ids, and a context never starts, because starting one
//! resolves the matching server's name. Everything that needs a started context answers
//! that it is not started.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceNpMatching2/Export.cpp:11-32` (codes; ten
//! contexts; the `0x100` flag of a context made by the `A` call), `:50-67` (ids 1 to 10
//! handed out in rotation), `:141-146` (destroy), `:194-203` (initialize: the size word at
//! 0x20 is 0x28 or 0x30), `:315-338` (terminate; create), `include/Api.hpp:5-27` (layouts).
//! Starting a context is in `startup_np_matching2_start.rs`, the callbacks and requests in
//! `startup_np_matching2_requests.rs`.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Registry, RegistryError, Value};

pub(crate) const LIB: &str = "libSceNpMatching2";
const ALREADY_INITIALIZED: u64 = 0x8055_0c02;
pub(crate) const NOT_INITIALIZED: u64 = 0x8055_0c03;
const CONTEXT_MAX: u64 = 0x8055_0c04;
pub(crate) const CONTEXT_NOT_FOUND: u64 = 0x8055_0c06;
pub(crate) const INVALID_ARGUMENT: u64 = 0x8055_0c0a;
const INVALID_CONTEXT_ID: u64 = 0x8055_0c0b;
const CONTEXTS: u16 = 10;
const CONTEXT_A: u16 = 0x100;
/// `SceNpMatching2InitializeParameter`: its size word, and the two sizes it may say (without
/// and with the SSL pool size).
const INITIALIZE_SIZE_AT: u64 = 0x20;
const INITIALIZE_SIZES: [u64; 2] = [0x28, 0x30];
/// `SceNpMatching2CreateContextParameterA`: user id, service label, size.
const CREATE_SIZE_AT: u64 = 8;
const CREATE_BYTES: u64 = 0x10;

#[derive(Default)]
pub(crate) struct Matching {
    pub(crate) initialized: bool,
    contexts: Vec<u16>,
    /// The id, less one, the next search for a free context starts at.
    next: u16,
}

pub(crate) type Shared = Arc<Mutex<Matching>>;

impl Matching {
    pub(crate) fn has(&self, context: u64) -> bool {
        self.contexts.contains(&(context as u16))
    }

    /// 0 for a live context of a started library, else why not.
    pub(crate) fn check(&self, context: u64) -> u64 {
        match (self.initialized, self.has(context)) {
            (false, _) => NOT_INITIALIZED,
            (true, false) => INVALID_CONTEXT_ID,
            (true, true) => 0,
        }
    }

    /// The next free id in rotation, with the `A` flag.
    fn free_id(&self) -> Option<u16> {
        let taken = |id: u16| self.contexts.iter().any(|live| live & !CONTEXT_A == id);
        let mut candidates = (0..CONTEXTS).map(|step| (self.next + step) % CONTEXTS + 1);
        candidates.find(|id| !taken(*id))
    }
}

fn word(args: &dyn crate::Args, address: u64) -> Result<u64, RegistryError> {
    let mut raw = [0u8; 8];
    args.read_memory(address, &mut raw)?;
    Ok(u64::from_le_bytes(raw))
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let matching = Shared::default();
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "10t3e5+JPnU",
        "sceNpMatching2Initialize",
        1,
        Arc::new(move |args| {
            let parameter = args.integer(0).unwrap_or(0);
            let mut matching = lock(&shared);
            if matching.initialized {
                return Ok(Value::Integer(ALREADY_INITIALIZED));
            }
            let size = match parameter {
                0 => None,
                _ => word(args, parameter + INITIALIZE_SIZE_AT).ok(),
            };
            if !size.is_some_and(|size| INITIALIZE_SIZES.contains(&size)) {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            matching.initialized = true;
            Ok(Value::Integer(0))
        }),
    )?;
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "Mqp3lJ+sjy4",
        "sceNpMatching2Terminate",
        0,
        Arc::new(move |_| {
            let mut matching = lock(&shared);
            if !matching.initialized {
                return Ok(Value::Integer(NOT_INITIALIZED));
            }
            *matching = Matching::default();
            Ok(Value::Integer(0))
        }),
    )?;
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "ajvzc8e2upo",
        "sceNpMatching2CreateContextA",
        2,
        Arc::new(move |args| {
            let parameter = args.integer(0).unwrap_or(0);
            let output = args.integer(1).unwrap_or(0);
            let mut matching = lock(&shared);
            if !matching.initialized {
                return Ok(Value::Integer(NOT_INITIALIZED));
            }
            let size = match parameter {
                0 => None,
                _ => word(args, parameter + CREATE_SIZE_AT).ok(),
            };
            if output == 0 || size != Some(CREATE_BYTES) {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let Some(id) = matching.free_id() else {
                return Ok(Value::Integer(CONTEXT_MAX));
            };
            let context = id | CONTEXT_A;
            if args.write_memory(output, &context.to_le_bytes()).is_err() {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            matching.contexts.push(context);
            matching.next = id % CONTEXTS;
            Ok(Value::Integer(0))
        }),
    )?;
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "Nz-ZE7ur32I",
        "sceNpMatching2DestroyContext",
        1,
        Arc::new(move |args| {
            let context = args.integer(0).unwrap_or(0);
            let mut matching = lock(&shared);
            let answer = matching.check(context);
            if answer == 0 {
                matching.contexts.retain(|live| *live != context as u16);
            }
            Ok(Value::Integer(answer))
        }),
    )?;
    crate::startup_np_matching2_start::register(registry, Arc::clone(&matching))?;
    crate::startup_np_matching2_requests::register(registry, matching)
}

/// The state holds whole values under any panic: every change is one assignment.
pub(crate) fn lock(matching: &Shared) -> MutexGuard<'_, Matching> {
    match matching.lock() {
        Ok(matching) => matching,
        Err(poisoned) => poisoned.into_inner(),
    }
}
