//! libSceNpAuth for a user who is signed out of the PlayStation Network.
//!
//! - Requests: up to 16 (REQUEST_MAX after), ids `0x10000001` plus the lowest free slot.
//!   `CreateAsyncRequest(param *)` checks the 24-byte parameter's size; `DeleteRequest` removes
//!   one, `AbortRequest` marks it (its authorization then completes ABORTED). An unknown id is
//!   REQUEST_NOT_FOUND, an id of 0 or below INVALID_ARGUMENT.
//! - `GetAuthorizationCodeV3(id, param *, code *, issuer *)` (a 32-byte parameter: size, user
//!   id at 8, client id and scope pointers at 16 and 24) and `GetIdTokenV3(id, param *, token *)`
//!   (40 bytes: also the client secret at 32): null pointers, a user id of -1 or a null pointer
//!   field are INVALID_ARGUMENT, a wrong size INVALID_SIZE. Then the request's one
//!   authorization completes SIGNED_OUT (a second one is INVALID_ARGUMENT); the call returns
//!   0 and the poll reports it. No output is written: they are written only on success.
//! - `PollAsync(id, int *result)`: RUNNING (1) before the authorization and on the first poll
//!   after it, then the result written and 0.
//!
//! reference-matched: rps5e `ps5hle/np_auth.rs` (the codes, the parameter layouts and sizes,
//! the request table and ids, the single authorization, the poll), AnyPS5
//! `libSceNpAuth/Export.cpp` (the same codes, SIGNED_OUT `0x80550006`, abort, the poll's first
//! RUNNING after completion).

use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceNpAuth";
const INVALID_ARGUMENT: u64 = 0x8055_0301;
const INVALID_SIZE: u64 = 0x8055_0302;
const ABORTED: u64 = 0x8055_0304;
const REQUEST_MAX: u64 = 0x8055_0305;
const REQUEST_NOT_FOUND: u64 = 0x8055_0306;
const SIGNED_OUT: u64 = 0x8055_0006;
const RUNNING: u64 = 1;
const REQUESTS: usize = 16;
const ID_BASE: i32 = 0x1000_0000;
const ASYNC_PARAMETER_BYTES: u64 = 24;
const CODE_PARAMETER_BYTES: u64 = 32;
const TOKEN_PARAMETER_BYTES: u64 = 40;

/// An asynchronous request (no title imports `sceNpAuthCreateRequest`, the synchronous form).
#[derive(Clone, Copy, Default)]
struct Request {
    used: bool,
    aborted: bool,
    polled: bool,
    result: u64,
}

#[derive(Default)]
struct State {
    requests: [Option<Request>; REQUESTS],
}

impl State {
    fn find(&mut self, id: u64) -> Result<(usize, &mut Request), u64> {
        let id = id as i32;
        if id <= 0 {
            return Err(INVALID_ARGUMENT);
        }
        let slot = usize::try_from(id - ID_BASE - 1).map_err(|_| REQUEST_NOT_FOUND)?;
        match self.requests.get_mut(slot) {
            Some(Some(request)) => Ok((slot, request)),
            _ => Err(REQUEST_NOT_FOUND),
        }
    }
}

type Function = fn(&dyn Args, &mut State) -> Result<u64, RegistryError>;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(Mutex::new(State::default()));
    let rows: [(&str, &str, usize, Function); 6] = [
        (
            "N+mr7GjTvr8",
            "sceNpAuthCreateAsyncRequest",
            1,
            create_async,
        ),
        ("H8wG9Bk-nPc", "sceNpAuthDeleteRequest", 1, delete),
        ("cE7wIsqXdZ8", "sceNpAuthAbortRequest", 1, abort),
        ("gjSyfzSsDcE", "sceNpAuthPollAsync", 2, poll),
        ("KI4dHLlTNl0", "sceNpAuthGetAuthorizationCodeV3", 4, code),
        ("RdsFVsgSpZY", "sceNpAuthGetIdTokenV3", 3, token),
    ];
    for (nid, name, arity, function) in rows {
        let state = Arc::clone(&state);
        let call = move |args: &dyn Args| {
            let mut held = state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            function(args, &mut held).map(Value::Integer)
        };
        registry.register_with_arity(LIB, nid, name, arity, Arc::new(call))?;
    }
    Ok(())
}

fn value(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn create_async(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    let parameter = value(args, 0);
    if parameter == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    if size(args, parameter)? != ASYNC_PARAMETER_BYTES {
        return Ok(INVALID_SIZE);
    }
    let Some(slot) = state.requests.iter().position(Option::is_none) else {
        return Ok(REQUEST_MAX);
    };
    state.requests[slot] = Some(Request::default());
    Ok((ID_BASE as u64) + slot as u64 + 1)
}

fn delete(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    Ok(match state.find(value(args, 0)) {
        Ok((slot, _)) => {
            state.requests[slot] = None;
            0
        }
        Err(code) => code,
    })
}

fn abort(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    Ok(match state.find(value(args, 0)) {
        Ok((_, request)) => {
            request.aborted = true;
            0
        }
        Err(code) => code,
    })
}

fn poll(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    let output = value(args, 1);
    if output == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let request = match state.find(value(args, 0)) {
        Ok((_, request)) => request,
        Err(code) => return Ok(code),
    };
    if !request.used || !request.polled {
        request.polled = request.used;
        return Ok(RUNNING);
    }
    args.write_memory(output, &(request.result as u32).to_le_bytes())?;
    Ok(0)
}

fn code(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    authorize(args, state, CODE_PARAMETER_BYTES, &[16, 24])
}

fn token(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    authorize(args, state, TOKEN_PARAMETER_BYTES, &[16, 24, 32])
}

/// Checks `(id, param *, out *)`'s parameter (its size, the user id at 8, the pointers at
/// `pointers`), then completes the request's authorization signed out.
fn authorize(
    args: &dyn Args,
    state: &mut State,
    bytes: u64,
    pointers: &[usize],
) -> Result<u64, RegistryError> {
    let (parameter, output) = (value(args, 1), value(args, 2));
    if parameter == 0 || output == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    if size(args, parameter)? != bytes {
        return Ok(INVALID_SIZE);
    }
    let mut block = vec![0u8; bytes as usize];
    args.read_memory(parameter, &mut block)?;
    let word = |at: usize| u64::from_le_bytes(block[at..at + 8].try_into().unwrap_or([0; 8]));
    let user = i32::from_le_bytes(block[8..12].try_into().unwrap_or([0; 4]));
    if user == -1 || pointers.iter().any(|at| word(*at) == 0) {
        return Ok(INVALID_ARGUMENT);
    }
    let request = match state.find(value(args, 0)) {
        Ok((_, request)) => request,
        Err(code) => return Ok(code),
    };
    if request.used {
        request.result = INVALID_ARGUMENT;
        return Ok(INVALID_ARGUMENT);
    }
    request.used = true;
    request.result = if request.aborted { ABORTED } else { SIGNED_OUT };
    Ok(0)
}

fn size(args: &dyn Args, parameter: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0u8; 8];
    args.read_memory(parameter, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}
