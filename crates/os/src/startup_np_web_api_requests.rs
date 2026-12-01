//! libSceNpWebApi's requests, for a user who is signed out. A request is an object under a
//! user context; sending it is where the library needs the account, and answers that the
//! user is not signed in. No response ever exists, so there is nothing to read.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceNpWebApi/Export.cpp:153-159` (ids: the
//! user context's id over a 32-bit counter from 1), `:175-198` (create writes the id; a send
//! starts the timeout and answers `NOT_SIGNED_IN`), `:275-285` (create's checks),
//! `:327-333` (delete), `:390-397` (a read: `ABORTED` once the request ran out, else
//! libSceHttp's `INVALID_ID`, no HTTP request being behind it), `:486-500` (the timeout
//! scan, at most once a millisecond), `:657-663` (timeouts, in microseconds);
//! `include/Api.hpp:23-29` (the content parameter). Methods above DELETE (3) are refused for
//! every title (the reference: only for titles built with SDK 2.50 or later).

use std::sync::Arc;

use crate::startup_np_web_api::{INVALID_ARGUMENT, LIB, Request, Shared, WebApi, lock};
use crate::{Registry, RegistryError, Value};

const REQUEST_NOT_FOUND: u64 = 0x8055_2906;
const NOT_SIGNED_IN: u64 = 0x8055_2907;
const INVALID_CONTENT_PARAMETER: u64 = 0x8055_2908;
const ABORTED: u64 = 0x8055_2909;
const HTTP_INVALID_ID: u64 = 0x8043_1100;
const METHOD_DELETE: u64 = 3;
const CONTENT_PARAMETER_BYTES: usize = 32;
/// Microseconds between two scans for requests that ran out.
const SCAN_PERIOD: u64 = 1000;
/// Not a code: the mark of a user context with no request id left, which stops by name.
const IDS_IN_USE: u64 = 0;

impl WebApi {
    fn request(&mut self, id: u64) -> Result<&mut Request, u64> {
        let user = self.user_context((id >> 32) as u32)?;
        user.requests.get_mut(&id).ok_or(REQUEST_NOT_FOUND)
    }

    /// A new request of user context `context`: the next counter value over the context's
    /// id, stepping down past ids still in use.
    fn create_request(&mut self, context: u32) -> Result<u64, u64> {
        let next = self.last_request % u32::MAX + 1;
        let user = self.user_context(context)?;
        let base = u64::from(context) << 32;
        let mut ids = (1..=u64::from(next)).rev().map(|counter| base | counter);
        let id = ids.find(|id| !user.requests.contains_key(id));
        let id = id.ok_or(IDS_IN_USE)?;
        user.requests.insert(id, Request::default());
        self.last_request = next;
        Ok(id)
    }

    fn send(&mut self, id: u64) -> u64 {
        let now = self.now();
        match self.request(id) {
            Ok(request) => {
                if request.timeout != 0 && request.end.is_none() {
                    request.end = Some(now + u64::from(request.timeout));
                }
                NOT_SIGNED_IN
            }
            Err(code) => code,
        }
    }

    fn expire(&mut self) {
        let now = self.now();
        if now < self.last_scan + SCAN_PERIOD {
            return;
        }
        self.last_scan = now;
        for request in self.requests() {
            request.expired |= request.end.is_some_and(|end| end < now);
        }
    }
}

pub(crate) fn register(registry: &mut Registry, web_api: Shared) -> Result<(), RegistryError> {
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "rdgs5Z1MyFw",
        "sceNpWebApiCreateRequest",
        6,
        Arc::new(move |args| {
            let integer = |index| args.integer(index).unwrap_or(0);
            let (group, path, content, output) = (integer(1), integer(2), integer(4), integer(5));
            if group == 0 || path == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            if content != 0 {
                let mut parameter = [0u8; CONTENT_PARAMETER_BYTES];
                if args.read_memory(content, &mut parameter).is_err() {
                    return Ok(Value::Integer(INVALID_ARGUMENT));
                }
                let (length, kind) = parameter.split_at(8);
                if length.iter().any(|byte| *byte != 0) && kind[..8].iter().all(|byte| *byte == 0) {
                    return Ok(Value::Integer(INVALID_CONTENT_PARAMETER));
                }
            }
            if integer(3) as u32 as u64 > METHOD_DELETE {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let mut web_api = lock(&shared);
            let id = match web_api.create_request(integer(0) as u32) {
                Ok(id) => id,
                Err(IDS_IN_USE) => {
                    let reason = "every request id of the user context is in use";
                    return Err(RegistryError::new(LIB, "sceNpWebApiCreateRequest", reason));
                }
                Err(code) => return Ok(Value::Integer(code)),
            };
            if output != 0 && args.write_memory(output, &id.to_le_bytes()).is_err() {
                // The id could not be handed over, so the request is not kept.
                if let Ok(user) = web_api.user_context((id >> 32) as u32) {
                    user.requests.remove(&id);
                }
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "noQgleu+KLE",
        "sceNpWebApiDeleteRequest",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let mut web_api = lock(&shared);
            let code = match web_api.user_context((id >> 32) as u32) {
                Ok(user) => match user.requests.remove(&id) {
                    Some(_) => 0,
                    None => REQUEST_NOT_FOUND,
                },
                Err(code) => code,
            };
            Ok(Value::Integer(code))
        }),
    )?;
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "qWcbJkBj1Lg",
        "sceNpWebApiSetRequestTimeout",
        2,
        Arc::new(move |args| {
            let timeout = args.integer(1).unwrap_or(0) as u32;
            let mut web_api = lock(&shared);
            let code = match web_api.request(args.integer(0).unwrap_or(0)) {
                Ok(request) => {
                    request.timeout = timeout;
                    0
                }
                Err(code) => code,
            };
            Ok(Value::Integer(code))
        }),
    )?;
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "KjNeZ-29ysQ",
        "sceNpWebApiSendRequest2",
        4,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            Ok(Value::Integer(lock(&shared).send(id)))
        }),
    )?;
    let shared = Arc::clone(&web_api);
    registry.register_with_arity(
        LIB,
        "CQtPRSF6Ds8",
        "sceNpWebApiReadData",
        3,
        Arc::new(move |args| {
            if args.integer(1).unwrap_or(0) == 0 || args.integer(2).unwrap_or(0) == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let mut web_api = lock(&shared);
            let code = match web_api.request(args.integer(0).unwrap_or(0)) {
                Ok(request) if request.expired => ABORTED,
                Ok(_) => HTTP_INVALID_ID,
                Err(code) => code,
            };
            Ok(Value::Integer(code))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "gVNNyxf-1Sg",
        "sceNpWebApiCheckTimeout",
        0,
        Arc::new(move |_| {
            // The function returns nothing; a request that ran out shows in its read.
            lock(&web_api).expire();
            Ok(Value::Integer(0))
        }),
    )
}
