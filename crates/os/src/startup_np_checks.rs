//! libSceNpManager's questions to the PlayStation Network, each asked through a request:
//! whether the service is available to the user, whether the user has PlayStation Plus, and
//! the account's parental controls. The user is signed out, so each validates its arguments,
//! uses up its request and completes as `SIGNED_OUT`; no output is written.
//!
//! reference-matched: shadPS4Plus `np/np_manager.cpp:123-150` (availability), `:195-250`
//! (Plus: the null and size checks, features 1 to 3), `:379-420` (parental controls),
//! `np_manager.h:63-69` (the 56-byte Plus parameter).

use std::sync::Arc;

use crate::startup_np_requests::{INVALID_ARGUMENT, INVALID_SIZE, Shared, lock};
use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceNpManager";
/// `SceNpCheckPlusParameter`: size, user id, padding, features, 32 reserved bytes.
const PLUS_PARAMETER_BYTES: u64 = 56;
const PLUS_FEATURES_AT: usize = 16;
const PLUS_FEATURES: std::ops::RangeInclusive<u64> = 1..=3;

pub(crate) fn register(registry: &mut Registry, requests: Shared) -> Result<(), RegistryError> {
    let shared = Arc::clone(&requests);
    // The request the synchronous checks below are asked through (shadPS4Plus
    // `np/np_manager.cpp:71-74`).
    registry.register_with_arity(
        LIB,
        "GpLQDNKICac",
        "sceNpCreateRequest",
        0,
        Arc::new(move |_| Ok(Value::Integer(lock(&shared).create(false)))),
    )?;
    let shared = Arc::clone(&requests);
    registry.register_with_arity(
        LIB,
        "8Z2Jc5GvGDI",
        "sceNpCheckNpAvailabilityA",
        2,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            Ok(Value::Integer(lock(&shared).complete_signed_out(id)))
        }),
    )?;
    let shared = Arc::clone(&requests);
    registry.register_with_arity(
        LIB,
        "r6MyYJkryz8",
        "sceNpCheckPlus",
        3,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let parameter = args.integer(1).unwrap_or(0);
            let output = args.integer(2).unwrap_or(0);
            if id as u32 == 0 || parameter == 0 || output == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            let mut fields = [0u8; PLUS_FEATURES_AT + 8];
            args.read_memory(parameter, &mut fields)?;
            let word =
                |at: usize| u64::from_le_bytes(fields[at..at + 8].try_into().unwrap_or([0; 8]));
            if word(0) != PLUS_PARAMETER_BYTES {
                return Ok(Value::Integer(INVALID_SIZE));
            }
            if !PLUS_FEATURES.contains(&word(PLUS_FEATURES_AT)) {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            Ok(Value::Integer(lock(&shared).complete_signed_out(id)))
        }),
    )?;
    register_reachability(registry, Arc::clone(&requests))?;
    registry.register_with_arity(
        LIB,
        "m9L3O6yst-U",
        "sceNpGetParentalControlInfoA",
        4,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            let age = args.integer(2).unwrap_or(0);
            let information = args.integer(3).unwrap_or(0);
            if age == 0 || information == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            Ok(Value::Integer(lock(&requests).complete_signed_out(id)))
        }),
    )
}

/// `sceNpCheckNpReachability(request, user)` and `sceNpGetAccountAge(request, user, u8 *age)`:
/// a request is used up and completes `SIGNED_OUT`; the age is cleared first (null is
/// INVALID_ARGUMENT). reference-matched: rps5e `ps5hle/np_manager.rs:399-419,529-536`.
fn register_reachability(registry: &mut Registry, requests: Shared) -> Result<(), RegistryError> {
    let shared = Arc::clone(&requests);
    registry.register_with_arity(
        LIB,
        "KfGZg2y73oM",
        "sceNpCheckNpReachability",
        2,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0);
            Ok(Value::Integer(lock(&shared).complete_signed_out(id)))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "+4DegjBqV1g",
        "sceNpGetAccountAge",
        3,
        Arc::new(move |args| {
            let (id, age) = (args.integer(0).unwrap_or(0), args.integer(2).unwrap_or(0));
            if age == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            args.write_memory(age, &[0])?;
            Ok(Value::Integer(lock(&requests).complete_signed_out(id)))
        }),
    )
}
