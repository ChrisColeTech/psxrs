//! The calls that came before the ones with an `A`: the one state callback,
//! `function(user, state, id, argument)`, and the comparison of two online ids.
//!
//! - **The callback.** A null function is INVALID_ARGUMENT, and a second one is
//!   ALREADY_REGISTERED until the first is removed. Removing none is NOT_REGISTERED.
//!   `sceNpCheckCallback` tells it once that the user is signed out, before the others, and with
//!   no id. reference-matched: rps5e `ps5hle/src/np_manager.rs:125-138, 299-307`, AnyPS5
//!   `libSceNpManager/Export.cpp:942-958, 1215-1221, 1262-1267`; PS4Recomp
//!   `libSceNp/ps4_np_manager.c:735-747, 771-804` has the same checks, order and arguments.
//! - **`sceNpCmpOnlineId(first, second)`:** 0 when their names are the same (16 characters at
//!   most, or up to the first NUL), else NOT_MATCH. A null pointer is INVALID_ARGUMENT, and as
//!   in AnyPS5 so is one that cannot be read. reference-matched: shadPS4Plus
//!   `np/np_common.cpp:83-92`, AnyPS5 `libSceNpCommon/Export.cpp:91-100`, PS4Recomp
//!   `libSceNp/ps4_np_common.c:40-48`. `sceNpCmpNpId` is not here, because AnyPS5 refuses ids
//!   that the other two compare (a signed-out user's cleared id is one).

use std::sync::Arc;

use super::{
    ALREADY_REGISTERED, Callback, LIB, NOT_REGISTERED, ONLINE_ID_BYTES, STATE_SIGNED_OUT, Shared,
    USER, lock,
};
use crate::startup_np_requests::INVALID_ARGUMENT;
use crate::{Args, GuestCall, Registry, RegistryError, Value};

const COMMON: &str = "libSceNpCommon";
const NOT_MATCH: u64 = 0x8055_0609;
/// The characters of an online id's name.
const NAME_BYTES: usize = 16;

pub(super) fn register(registry: &mut Registry, callbacks: &Shared) -> Result<(), RegistryError> {
    let shared = Arc::clone(callbacks);
    registry.register_with_arity(
        LIB,
        "VfRSmPmj8Q8",
        "sceNpRegisterStateCallback",
        2,
        Arc::new(move |args| {
            let function = args.integer(0).unwrap_or(0);
            let argument = args.integer(1).unwrap_or(0);
            let older = &mut lock(&shared).older;
            let code = match older {
                _ if function == 0 => INVALID_ARGUMENT,
                Some(_) => ALREADY_REGISTERED,
                None => {
                    *older = Some(Callback {
                        function,
                        argument,
                        told: false,
                    });
                    0
                }
            };
            Ok(Value::Integer(code))
        }),
    )?;
    let shared = Arc::clone(callbacks);
    registry.register_with_arity(
        LIB,
        "mjjTXh+NHWY",
        "sceNpUnregisterStateCallback",
        0,
        Arc::new(move |_| {
            let removed = lock(&shared).older.take();
            Ok(Value::Integer(removed.map_or(NOT_REGISTERED, |_| 0)))
        }),
    )?;
    registry.register_with_arity(
        COMMON,
        "dj+O5aD2a0Q",
        "sceNpCmpOnlineId",
        2,
        Arc::new(|args| {
            let names = (name(args, 0), name(args, 1));
            Ok(Value::Integer(match names {
                (Some(first), Some(second)) if first == second => 0,
                (Some(_), Some(_)) => NOT_MATCH,
                _ => INVALID_ARGUMENT,
            }))
        }),
    )
}

/// Tells the older callback, if it has not been told. The table is released before the
/// title's code runs.
pub(super) fn tell(args: &dyn Args, callbacks: &Shared) -> Result<(), RegistryError> {
    let waiting = match lock(callbacks).older.as_mut() {
        Some(older) if !older.told => {
            older.told = true;
            Some(*older)
        }
        _ => None,
    };
    if let Some(older) = waiting {
        args.guest_call(GuestCall::Function {
            entry: older.function,
            arguments: [USER, STATE_SIGNED_OUT, 0, older.argument],
        })?;
    }
    Ok(())
}

/// The name of the online id that an argument points to.
fn name(args: &dyn Args, index: usize) -> Option<Vec<u8>> {
    let address = args.integer(index).filter(|address| *address != 0)?;
    let mut id = [0; ONLINE_ID_BYTES];
    args.read_memory(address, &mut id).ok()?;
    let name = id[..NAME_BYTES].split(|byte| *byte == 0).next()?;
    Some(name.to_vec())
}
