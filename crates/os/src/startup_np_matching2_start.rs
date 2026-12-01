//! libSceNpMatching2: starting a context, which never succeeds offline, and the calls that
//! need a started one.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceNpMatching2/Export.cpp:110-122` (start:
//! the resolver times out; stop: not started), `:167-172` (server id).

use std::sync::Arc;

use crate::startup_np_matching2::{CONTEXT_NOT_FOUND, INVALID_ARGUMENT, LIB, NOT_INITIALIZED};
use crate::startup_np_matching2::{Shared, lock};
use crate::{Registry, RegistryError, Value};

const CONTEXT_NOT_STARTED: u64 = 0x8055_0c08;
const RESOLVER_TIMED_OUT: u64 = 0x8041_01e2;

pub(crate) fn register(registry: &mut Registry, matching: Shared) -> Result<(), RegistryError> {
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "7vjNQ6Z1op0",
        "sceNpMatching2ContextStart",
        2,
        Arc::new(move |_| {
            // Starting resolves the matching server's name, and no resolver answers.
            let answer = match lock(&shared).initialized {
                true => RESOLVER_TIMED_OUT,
                false => NOT_INITIALIZED,
            };
            Ok(Value::Integer(answer))
        }),
    )?;
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "-f6M4caNe8k",
        "sceNpMatching2ContextStop",
        1,
        Arc::new(move |args| {
            let stopped = match lock(&shared).check(args.integer(0).unwrap_or(0)) {
                0 => CONTEXT_NOT_STARTED,
                refused => refused,
            };
            Ok(Value::Integer(stopped))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "LhCPctIICxQ",
        "sceNpMatching2GetServerId",
        2,
        Arc::new(move |args| {
            let matching = lock(&matching);
            let answer = if !matching.initialized {
                NOT_INITIALIZED
            } else if args.integer(1).unwrap_or(0) == 0 {
                INVALID_ARGUMENT
            } else if matching.has(args.integer(0).unwrap_or(0)) {
                CONTEXT_NOT_STARTED
            } else {
                CONTEXT_NOT_FOUND
            };
            Ok(Value::Integer(answer))
        }),
    )
}
