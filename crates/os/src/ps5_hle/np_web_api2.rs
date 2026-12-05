//! libSceNpWebApi2 for a user who is signed out: library contexts (over a libSceHttp2
//! context), user contexts under them and requests under those, each an object with an id
//! that names its parents. Sending a request is where the account is needed: the user is
//! not signed in, no response ever exists, and push contexts (which need the network) are
//! not made (`requests`).
//!
//! reference-matched: AnyPS5 `libSceNpWebApi2/Export.cpp` (codes `0x8055_34xx`; library
//! context ids 1 to 0x7fff in rotation, a user context's id its library's over a 16-bit
//! slot, a request's its user context's over a 31-bit slot; one user context a user; the
//! checks and their order); rps5e `ps5hle/np_webapi2.rs:520-542` (a send answers
//! `NOT_SIGNED_IN` `0x8055_3407`; the method is a number, not checked).

mod requests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceNpWebApi2";
pub(super) const INVALID_ARGUMENT: u64 = 0x8055_3402;
const INVALID_LIB_CONTEXT_ID: u64 = 0x8055_3403;
pub(super) const INVALID_CONTEXT: u64 = 0x8055_3404;
pub(super) const USER_CONTEXT_NOT_FOUND: u64 = 0x8055_3405;
const USER_CONTEXT_EXISTS: u64 = 0x8055_340a;
const LIB_CONTEXTS: u32 = 0x7fff;
const USER_SLOTS: u32 = 0xffff;

#[derive(Default)]
pub(super) struct UserContext {
    user: u32,
    next_request: u32,
    /// The ids of its requests.
    pub requests: BTreeSet<u64>,
}

#[derive(Default)]
struct LibraryContext {
    next_user: u32,
    users: BTreeMap<u32, UserContext>,
}

#[derive(Default)]
pub(super) struct State {
    libraries: BTreeMap<u32, LibraryContext>,
    next_library: u32,
}

impl State {
    pub(super) fn user_context(&mut self, id: u32) -> Result<&mut UserContext, u64> {
        let library = self.libraries.get_mut(&(id >> 16)).ok_or(INVALID_CONTEXT)?;
        library.users.get_mut(&id).ok_or(USER_CONTEXT_NOT_FOUND)
    }
}

pub(super) struct WebApi2 {
    state: Mutex<State>,
}

type Call = fn(&WebApi2, &dyn Args) -> Result<u64, RegistryError>;

pub(super) fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// The next free id after `last` in `1..=limit`, in rotation, or none when all are taken.
fn rotate(last: &mut u32, limit: u32, taken: impl Fn(u32) -> bool) -> Option<u32> {
    for _ in 0..limit {
        *last = *last % limit + 1;
        if !taken(*last) {
            return Some(*last);
        }
    }
    None
}

impl WebApi2 {
    pub(super) fn lock(&self, name: &'static str) -> Result<MutexGuard<'_, State>, RegistryError> {
        self.state
            .lock()
            .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
    }

    /// `Initialize(http2 context, pool size)`: a library context id.
    fn initialize(&self, _: &dyn Args) -> Result<u64, RegistryError> {
        let mut state = self.lock("sceNpWebApi2Initialize")?;
        let libraries = &state.libraries;
        let taken = |id| libraries.contains_key(&id);
        let mut next = state.next_library;
        let Some(id) = rotate(&mut next, LIB_CONTEXTS, taken) else {
            return Ok(INVALID_CONTEXT);
        };
        state.next_library = next;
        state.libraries.insert(id, LibraryContext::default());
        Ok(u64::from(id))
    }

    fn terminate(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let mut state = self.lock("sceNpWebApi2Terminate")?;
        let gone = state.libraries.remove(&(arg(args, 0) as u32)).is_some();
        Ok(if gone { 0 } else { INVALID_CONTEXT })
    }

    /// `CreateUserContext(library, user)`: the user context id.
    fn create_user_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (library, user) = (arg(args, 0) as u32, arg(args, 1) as u32);
        if library == 0 || library > LIB_CONTEXTS {
            return Ok(INVALID_LIB_CONTEXT_ID);
        }
        if user == u32::MAX {
            return Ok(INVALID_ARGUMENT);
        }
        let mut state = self.lock("sceNpWebApi2CreateUserContext")?;
        let Some(context) = state.libraries.get_mut(&library) else {
            return Ok(INVALID_CONTEXT);
        };
        if context.users.values().any(|kept| kept.user == user) {
            return Ok(USER_CONTEXT_EXISTS);
        }
        let users = &context.users;
        let taken = |slot| users.contains_key(&(library << 16 | slot));
        let mut next = context.next_user;
        let Some(slot) = rotate(&mut next, USER_SLOTS, taken) else {
            return Ok(INVALID_ARGUMENT);
        };
        context.next_user = next;
        let id = library << 16 | slot;
        let kept = UserContext {
            user,
            ..UserContext::default()
        };
        context.users.insert(id, kept);
        Ok(u64::from(id))
    }

    fn delete_user_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let id = arg(args, 0) as u32;
        let mut state = self.lock("sceNpWebApi2DeleteUserContext")?;
        let Some(library) = state.libraries.get_mut(&(id >> 16)) else {
            return Ok(INVALID_CONTEXT);
        };
        let gone = library.users.remove(&id).is_some();
        Ok(if gone { 0 } else { USER_CONTEXT_NOT_FOUND })
    }
}

const ROWS: [(&str, &str, Call); 15] = [
    ("+o9816YQhqQ", "sceNpWebApi2Initialize", WebApi2::initialize),
    ("bEvXpcEk200", "sceNpWebApi2Terminate", WebApi2::terminate),
    (
        "sk54bi6FtYM",
        "sceNpWebApi2CreateUserContext",
        WebApi2::create_user_context,
    ),
    (
        "9X9+cneTGUU",
        "sceNpWebApi2DeleteUserContext",
        WebApi2::delete_user_context,
    ),
    (
        "3EI-OSJ65Xc",
        "sceNpWebApi2CreateRequest",
        WebApi2::create_request,
    ),
    (
        "vvzWO-DvG1s",
        "sceNpWebApi2DeleteRequest",
        WebApi2::delete_request,
    ),
    (
        "zpiPsH7dbFQ",
        "sceNpWebApi2AbortRequest",
        WebApi2::abort_request,
    ),
    (
        "egOOvrnF6mI",
        "sceNpWebApi2AddHttpRequestHeader",
        WebApi2::add_header,
    ),
    (
        "lQOCF84lvzw",
        "sceNpWebApi2SendRequest",
        WebApi2::send_request,
    ),
    ("OOY9+ObfKec", "sceNpWebApi2ReadData", WebApi2::no_response),
    (
        "hksbskNToEA",
        "sceNpWebApi2GetHttpResponseHeaderValue",
        WebApi2::no_response,
    ),
    (
        "HwP3aM+c85c",
        "sceNpWebApi2GetHttpResponseHeaderValueLength",
        WebApi2::no_response,
    ),
    (
        "NNVf18SlbT8",
        "sceNpWebApi2PushEventCreatePushContext",
        WebApi2::create_push_context,
    ),
    (
        "QafxeZM3WK4",
        "sceNpWebApi2PushEventDeletePushContext",
        WebApi2::push_context_done,
    ),
    (
        "AAj9X+4aGYA",
        "sceNpWebApi2PushEventStartPushContextCallback",
        WebApi2::start_push_context,
    ),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let service = Arc::new(WebApi2 {
        state: Mutex::new(State::default()),
    });
    for (nid, name, call) in ROWS {
        let service = Arc::clone(&service);
        let entry = move |args: &dyn Args| call(&service, args).map(Value::Integer);
        registry.register(LIBRARY, nid, name, Arc::new(entry))?;
    }
    Ok(())
}
