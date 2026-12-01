//! libSceNpManager's requests: the objects a title creates to ask the PlayStation Network
//! something, polls, aborts and deletes. The user is signed out, so a request that is used
//! completes at once with `SIGNED_OUT`; an asynchronous one reports it through the poll.
//!
//! reference-matched: shadPS4Plus `np/np_manager.cpp:20-64` (states, lowest free index, ids
//! from `0x20000001`), `:71-82` (create), `:424-507` (abort, wait, poll, delete),
//! `np_manager.h:17-18, 76-81` (32 requests, the 24-byte parameter), `np_error.h` (codes).

use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Registry, RegistryError, Value};

pub(crate) const INVALID_ARGUMENT: u64 = 0x8055_0003;
pub(crate) const SIGNED_OUT: u64 = 0x8055_0006;
pub(crate) const INVALID_SIZE: u64 = 0x8055_0011;
const ABORTED: u64 = 0x8055_0012;
const REQUEST_MAX: u64 = 0x8055_0013;
const REQUEST_NOT_FOUND: u64 = 0x8055_0014;
pub(crate) const INVALID_ID: u64 = 0x8055_0015;
/// Requests a process may hold at once.
const REQUESTS: usize = 32;
/// The first request's id is this plus one.
const ID_BASE: u32 = 0x2000_0000;
/// `SceNpCreateAsyncRequestParameter`: size, affinity mask, thread priority, padding.
const ASYNC_PARAMETER_BYTES: u64 = 24;
const LIB: &str = "libSceNpManager";

#[derive(Clone, Copy, PartialEq)]
enum Progress {
    Ready,
    Aborted,
    Complete,
}

#[derive(Clone, Copy)]
struct Request {
    progress: Progress,
    asynchronous: bool,
    result: u64,
}

#[derive(Default)]
pub(crate) struct Requests([Option<Request>; REQUESTS]);

pub(crate) type Shared = Arc<Mutex<Requests>>;

impl Requests {
    pub(crate) fn create(&mut self, asynchronous: bool) -> u64 {
        let Some(index) = self.0.iter().position(Option::is_none) else {
            return REQUEST_MAX;
        };
        self.0[index] = Some(Request {
            progress: Progress::Ready,
            asynchronous,
            result: 0,
        });
        u64::from(ID_BASE) + index as u64 + 1
    }

    /// The request an id names. Ids are 32-bit: the upper half of the register is not read.
    fn slot(&mut self, id: u64) -> Option<&mut Option<Request>> {
        let index = (id as u32).checked_sub(ID_BASE + 1)?;
        self.0.get_mut(index as usize)
    }

    /// Uses a request for a question to the network, which a signed-out user cannot ask.
    /// The answer to the caller: a used request is refused, an aborted one says so, and a
    /// fresh one completes as signed out, which an asynchronous request reports through
    /// its poll while the call itself answers 0.
    pub(crate) fn complete_signed_out(&mut self, id: u64) -> u64 {
        let Some(request) = self.slot(id).and_then(Option::as_mut) else {
            return REQUEST_NOT_FOUND;
        };
        match request.progress {
            Progress::Complete => {
                request.result = INVALID_ARGUMENT;
                INVALID_ARGUMENT
            }
            Progress::Aborted => {
                request.result = ABORTED;
                ABORTED
            }
            Progress::Ready => {
                request.progress = Progress::Complete;
                request.result = SIGNED_OUT;
                if request.asynchronous { 0 } else { SIGNED_OUT }
            }
        }
    }

    /// The result of an asynchronous request that has been used or aborted.
    fn result(&mut self, id: u64) -> Result<u64, u64> {
        let request = self
            .slot(id)
            .and_then(Option::as_mut)
            .ok_or(REQUEST_NOT_FOUND)?;
        if !request.asynchronous || request.progress == Progress::Ready {
            return Err(INVALID_ID);
        }
        Ok(request.result)
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<Shared, RegistryError> {
    let requests = Shared::default();
    let shared = Arc::clone(&requests);
    registry.register_with_arity(
        LIB,
        "eiqMCt9UshI",
        "sceNpCreateAsyncRequest",
        1,
        Arc::new(move |args| {
            let parameter = args.integer(0).unwrap_or(0);
            if parameter == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let mut size = [0u8; 8];
            args.read_memory(parameter, &mut size)?;
            if u64::from_le_bytes(size) != ASYNC_PARAMETER_BYTES {
                return Ok(Value::Integer(INVALID_SIZE));
            }
            Ok(Value::Integer(lock(&shared).create(true)))
        }),
    )?;
    let shared = Arc::clone(&requests);
    registry.register_with_arity(
        LIB,
        "S7QTn72PrDw",
        "sceNpDeleteRequest",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let removed = lock(&shared).slot(id).and_then(Option::take);
            let answer = if removed.is_some() {
                0
            } else {
                REQUEST_NOT_FOUND
            };
            Ok(Value::Integer(answer))
        }),
    )?;
    let shared = Arc::clone(&requests);
    registry.register_with_arity(
        LIB,
        "OzKvTvg3ZYU",
        "sceNpAbortRequest",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let mut requests = lock(&shared);
            let Some(request) = requests.slot(id).and_then(Option::as_mut) else {
                return Ok(Value::Integer(REQUEST_NOT_FOUND));
            };
            // Aborting a request that has completed changes nothing. The result becomes
            // `ABORTED` when the request is next used, as in the reference.
            if request.progress != Progress::Complete {
                request.progress = Progress::Aborted;
            }
            Ok(Value::Integer(0))
        }),
    )?;
    // Poll and wait answer alike: nothing is ever in flight, so the result is there.
    for (nid, name) in [
        ("uqcPJLWL08M", "sceNpPollAsync"),
        ("jyi5p9XWUSs", "sceNpWaitAsync"),
    ] {
        let shared = Arc::clone(&requests);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            2,
            Arc::new(move |args| {
                let id = args.integer(0).unwrap_or(0);
                let output = args.integer(1).unwrap_or(0);
                if output == 0 {
                    return Ok(Value::Integer(INVALID_ARGUMENT));
                }
                let result = match lock(&shared).result(id) {
                    Ok(result) => result,
                    Err(code) => return Ok(Value::Integer(code)),
                };
                args.write_memory(output, &(result as u32).to_le_bytes())?;
                Ok(Value::Integer(0))
            }),
        )?;
    }
    Ok(requests)
}

/// The table holds whole entries under any panic: every change is one field or one slot.
pub(crate) fn lock(requests: &Shared) -> MutexGuard<'_, Requests> {
    match requests.lock() {
        Ok(requests) => requests,
        Err(poisoned) => poisoned.into_inner(),
    }
}
