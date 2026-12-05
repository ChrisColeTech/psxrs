//! The callbacks a signed-out user's state never calls: PlayStation Network reachability (it
//! stays unavailable) and premium events (none come offline). They are kept, so a second
//! reachability callback is refused and an unregister knows whether there was one.
//!
//! - `sceNpRegisterNpReachabilityStateCallback(callback, argument)`: null is
//!   INVALID_ARGUMENT, a second is ALREADY_REGISTERED; `sceNpUnregisterNpReachabilityState
//!   Callback()` is NOT_REGISTERED without one.
//! - `sceNpRegisterPremiumEventCallback(callback, argument)`: null is INVALID_ARGUMENT;
//!   `sceNpUnregisterPremiumEventCallback()` answers 0.
//!
//! reference-matched: rps5e `ps5hle/np_manager.rs:160-192,257-261,716-719`.

use std::sync::{Arc, Mutex};

use super::{ALREADY_REGISTERED, LIB, NOT_REGISTERED};
use crate::startup_np_requests::INVALID_ARGUMENT;
use crate::{Args, Registry, RegistryError, Value};

#[derive(Default)]
struct Kept {
    reachability: Option<(u64, u64)>,
    premium: Option<(u64, u64)>,
}

type Function = fn(&dyn Args, &mut Kept) -> u64;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let kept = Arc::new(Mutex::new(Kept::default()));
    let rows: [(&str, &str, Function); 4] = [
        (
            "hw5KNqAAels",
            "sceNpRegisterNpReachabilityStateCallback",
            |args, kept| match (callback(args), kept.reachability) {
                (None, _) => INVALID_ARGUMENT,
                (_, Some(_)) => ALREADY_REGISTERED,
                (callback, None) => {
                    kept.reachability = callback;
                    0
                }
            },
        ),
        (
            "cRILAEvn+9M",
            "sceNpUnregisterNpReachabilityStateCallback",
            |_, kept| match kept.reachability.take() {
                Some(_) => 0,
                None => NOT_REGISTERED,
            },
        ),
        (
            "+yqjab2fUJA",
            "sceNpRegisterPremiumEventCallback",
            |args, kept| match callback(args) {
                None => INVALID_ARGUMENT,
                callback => {
                    kept.premium = callback;
                    0
                }
            },
        ),
        (
            "-Rjp3-YViXc",
            "sceNpUnregisterPremiumEventCallback",
            |_, kept| {
                kept.premium = None;
                0
            },
        ),
    ];
    for (nid, name, function) in rows {
        let kept = Arc::clone(&kept);
        let call = move |args: &dyn Args| {
            let mut held = kept
                .lock()
                .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))?;
            Ok(Value::Integer(function(args, &mut held)))
        };
        registry.register(LIB, nid, name, Arc::new(call))?;
    }
    Ok(())
}

/// The callback and its argument; none when the callback is null.
fn callback(args: &dyn Args) -> Option<(u64, u64)> {
    let function = args.integer(0).unwrap_or(0);
    (function != 0).then(|| (function, args.integer(1).unwrap_or(0)))
}
