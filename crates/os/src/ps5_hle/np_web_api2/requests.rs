//! Requests under a user context, for a user who is signed out: made and deleted as objects;
//! a send answers that the user is not signed in, so no response ever exists and the
//! response's data and headers are not there. Nothing is ever in flight, so an abort has
//! nothing to stop, and a header (its name and value read) is never sent. A push context needs the
//! network, so none is made; starting or deleting one checks only its id's memory.
//!
//! reference-matched: AnyPS5 `libSceNpWebApi2/Export.cpp:190-233, 250-259, 269-282, 339-343,
//! 353-366, 376-410` (the checks and codes: a content parameter with a length and no type is
//! `INVALID_CONTENT_PARAMETER`, names and values up to 4,096 bytes, `UNAVAILABLE`
//! `0x8055_3406` for what needs a response or the network, a 37-byte push context id); rps5e
//! `ps5hle/np_webapi2.rs:520-542` (the send: `NOT_SIGNED_IN`, the response information's
//! status and size written 0).

use super::{INVALID_ARGUMENT, WebApi2, arg};
use crate::{Args, RegistryError};

const REQUEST_NOT_FOUND: u64 = 0x8055_3406;
const UNAVAILABLE: u64 = 0x8055_3406;
const NOT_SIGNED_IN: u64 = 0x8055_3407;
const INVALID_CONTENT_PARAMETER: u64 = 0x8055_3408;
const TEXT_LIMIT: usize = 4096;
const PUSH_CONTEXT_ID: usize = 37;
const REQUEST_SLOTS: u32 = 0x7fff_ffff;

/// The length of the NUL-terminated text at `address`, at most `TEXT_LIMIT` bytes.
fn text(args: &dyn Args, address: u64) -> Option<usize> {
    for length in 0..TEXT_LIMIT {
        let mut byte = [0];
        args.read_memory(address + length as u64, &mut byte).ok()?;
        if byte[0] == 0 {
            return Some(length);
        }
    }
    None
}

fn word(args: &dyn Args, address: u64) -> Option<u64> {
    let mut bytes = [0; 8];
    args.read_memory(address, &mut bytes).ok()?;
    Some(u64::from_le_bytes(bytes))
}

impl WebApi2 {
    fn with_request(
        &self,
        name: &'static str,
        id: u64,
        change: impl FnOnce(&mut super::UserContext, u64) -> u64,
    ) -> Result<u64, RegistryError> {
        let mut state = self.lock(name)?;
        let user = match state.user_context((id >> 32) as u32) {
            Ok(user) => user,
            Err(code) => return Ok(code),
        };
        if !user.requests.contains(&id) {
            return Ok(REQUEST_NOT_FOUND);
        }
        Ok(change(user, id))
    }

    /// `CreateRequest(user context, api group, path, method, content parameter, *id)`.
    pub(super) fn create_request(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (context, group, path) = (arg(args, 0) as u32, arg(args, 1), arg(args, 2));
        let (content, out) = (arg(args, 4), arg(args, 5));
        if group == 0 || path == 0 {
            return Ok(INVALID_ARGUMENT);
        }
        if content != 0 {
            let Some(length) = word(args, content) else {
                return Ok(INVALID_ARGUMENT);
            };
            let kind = if length == 0 {
                Some(0)
            } else {
                word(args, content + 8)
            };
            match kind {
                None => return Ok(INVALID_ARGUMENT),
                Some(0) if length != 0 => return Ok(INVALID_CONTENT_PARAMETER),
                Some(_) => {}
            }
        }
        if out == 0 {
            return Ok(INVALID_ARGUMENT);
        }
        let mut state = self.lock("sceNpWebApi2CreateRequest")?;
        let user = match state.user_context(context) {
            Ok(user) => user,
            Err(code) => return Ok(code),
        };
        let requests = &user.requests;
        let taken = |slot| requests.contains(&(u64::from(context) << 32 | u64::from(slot)));
        let mut next = user.next_request;
        let Some(slot) = super::rotate(&mut next, REQUEST_SLOTS, taken) else {
            return Ok(INVALID_ARGUMENT);
        };
        let id = u64::from(context) << 32 | u64::from(slot);
        if args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(INVALID_ARGUMENT);
        }
        user.next_request = next;
        user.requests.insert(id);
        Ok(0)
    }

    pub(super) fn delete_request(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        self.with_request("sceNpWebApi2DeleteRequest", arg(args, 0), |user, id| {
            user.requests.remove(&id);
            0
        })
    }

    pub(super) fn abort_request(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        self.with_request("sceNpWebApi2AbortRequest", arg(args, 0), |_, _| 0)
    }

    /// `AddHttpRequestHeader(request, name, value)`: both texts must be readable.
    pub(super) fn add_header(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (name, value) = (arg(args, 1), arg(args, 2));
        let read = name != 0 && value != 0 && text(args, name).is_some();
        if !read || text(args, value).is_none() {
            return Ok(INVALID_ARGUMENT);
        }
        self.with_request("sceNpWebApi2AddHttpRequestHeader", arg(args, 0), |_, _| 0)
    }

    /// `SendRequest(request, data, size, *response information)`: the user is not signed in.
    pub(super) fn send_request(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let info = arg(args, 3);
        let found = self.with_request("sceNpWebApi2SendRequest", arg(args, 0), |_, _| 0)?;
        if found != 0 {
            return Ok(found);
        }
        let status = info != 0 && args.write_memory(info, &[0; 4]).is_err();
        if status || (info != 0 && args.write_memory(info + 24, &[0; 8]).is_err()) {
            return Ok(INVALID_ARGUMENT);
        }
        Ok(NOT_SIGNED_IN)
    }

    /// `ReadData`, `GetHttpResponseHeaderValue(Length)`: there is no response.
    pub(super) fn no_response(&self, _: &dyn Args) -> Result<u64, RegistryError> {
        Ok(UNAVAILABLE)
    }

    /// `PushEventCreatePushContext(user context, *id)`: a push context needs the network.
    pub(super) fn create_push_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        Ok(if arg(args, 1) == 0 {
            INVALID_ARGUMENT
        } else {
            UNAVAILABLE
        })
    }

    /// `PushEventDeletePushContext(user context, *id)`: none was made.
    pub(super) fn push_context_done(&self, _: &dyn Args) -> Result<u64, RegistryError> {
        Ok(0)
    }

    /// `PushEventStartPushContextCallback(user context, *id)`: the id's 37 bytes are read.
    pub(super) fn start_push_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let id = arg(args, 1);
        let mut bytes = [0; PUSH_CONTEXT_ID];
        if id == 0 || args.read_memory(id, &mut bytes).is_err() {
            return Ok(INVALID_ARGUMENT);
        }
        Ok(0)
    }
}
