//! The NP toolkit's user event callback: `sceUserServiceRegisterEventCallback(function,
//! argument)` and its unregister. The events are users logging in and out, which never happens
//! while a title runs here, so a registered function is never called and nothing needs to
//! be kept: registering one twice and removing one that is not registered both succeed. Before
//! the service is initialized both are NOT_INITIALIZED; a null function registers nothing and
//! succeeds, and is INVALID_ARGUMENT to unregister.
//! reference-matched: rps5e `ps5hle/user_service.rs:315-345` (a PS5's libSceUserService).
//! shadPS4Plus answers 0 without looking (`system/userservice.cpp:1180-1183`).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::{INVALID_ARGUMENT, NOT_INITIALIZED, UserService};
use crate::{Registry, RegistryError, Value};

const TOOLKIT: &str = "libSceUserServiceForNpToolkit";

pub(super) fn register(
    registry: &mut Registry,
    state: &Arc<UserService>,
) -> Result<(), RegistryError> {
    for (nid, name, null) in [
        ("wuI7c7UNk0A", "sceUserServiceRegisterEventCallback", 0),
        (
            "spW--yoLQ9o",
            "sceUserServiceUnregisterEventCallback",
            INVALID_ARGUMENT,
        ),
    ] {
        let state = Arc::clone(state);
        registry.register_with_arity(
            TOOLKIT,
            nid,
            name,
            2,
            Arc::new(move |args| {
                Ok(Value::Integer(
                    match (
                        state.initialized.load(Ordering::SeqCst),
                        args.integer(0).unwrap_or(0),
                    ) {
                        (false, _) => NOT_INITIALIZED,
                        (true, 0) => null,
                        (true, _) => 0,
                    },
                ))
            }),
        )?;
    }
    Ok(())
}
