//! libSceNpEntitlementAccess for a console signed out of the PlayStation Network, with the
//! title's own package installed and no add-on.
//!
//! - `Initialize(init *, boot *)`: null is PARAMETER; a second call ALREADY_INITIALIZED; the
//!   init parameter's 32 reserved bytes must be 0 (PARAMETER); the boot parameter's 32 bytes
//!   are written 0. The other calls but the two add-on queries are NOT_INITIALIZED before it.
//! - `GetGameTrialsFlag(u32 *)`: 0, the full game.
//! - `GetAddcontEntitlementInfoList(service, list, count, u32 *hits)`: 0 hits, the list's
//!   `count` records cleared; `GetAddcontEntitlementInfo(service, label *, info *)`: the record
//!   cleared and NO_ENTITLEMENT, the label asked for written to the log once.
//! - Requests (`RequestConsumeUnifiedEntitlement`, `PollConsumeEntitlement`) and
//!   `GenerateTransactionId` need an account: SIGNED_OUT. None is ever made, so
//!   `AbortRequest` and `DeleteRequest` find none (REQUEST_NOT_FOUND).
//!
//! reference-matched: AnyPS5 `libSceNpEntitlementAccess/Export.cpp` (the signed-out answers,
//! the second initialize, the reserved check, the record: a 17-byte label, 3 bytes of padding,
//! package type, download status) and rps5e `ps5hle/np_entitlement.rs` (the `0x817d` codes, the
//! boot parameter and records cleared, NOT_INITIALIZED, abort and delete of an unknown
//! request). For an unknown label AnyPS5 answers `0x80558007`, rps5e and AnyPS5's own
//! `GetEntitlementKey` `0x817d0007`, which is used; AnyPS5 answers 0 to abort and delete of
//! no request, rps5e REQUEST_NOT_FOUND, which is used.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use crate::startup_np_requests::SIGNED_OUT;
use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceNpEntitlementAccess";
const NOT_INITIALIZED: u64 = 0x817d_0001;
const PARAMETER: u64 = 0x817d_0002;
const ALREADY_INITIALIZED: u64 = 0x817d_0003;
const NO_ENTITLEMENT: u64 = 0x817d_0007;
const REQUEST_NOT_FOUND: u64 = 0x817d_0015;
const PARAMETER_BYTES: usize = 32;
const LABEL_BYTES: usize = 17;
const RECORD_BYTES: usize = 28;

#[derive(Default)]
struct State {
    initialized: bool,
    /// The add-on labels already written to the log.
    asked: BTreeSet<Vec<u8>>,
}

type Function = fn(&dyn Args, &mut State) -> Result<u64, RegistryError>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(Mutex::new(State::default()));
    let rows: [(&str, &str, Function); 9] = [
        (
            "jO8DM8oyego",
            "sceNpEntitlementAccessInitialize",
            initialize,
        ),
        (
            "y7JD1gfwyfA",
            "sceNpEntitlementAccessGetGameTrialsFlag",
            trials,
        ),
        (
            "TFyU+KFBv54",
            "sceNpEntitlementAccessGetAddcontEntitlementInfoList",
            list,
        ),
        (
            "xddD23+8TfQ",
            "sceNpEntitlementAccessGetAddcontEntitlementInfo",
            info,
        ),
        (
            "IQtb-TaIjSM",
            "sceNpEntitlementAccessGenerateTransactionId",
            |args, state| {
                let answer = if value(args, 0) == 0 {
                    PARAMETER
                } else {
                    SIGNED_OUT
                };
                Ok(ready(state).unwrap_or(answer))
            },
        ),
        (
            "eOxGbG3sPb0",
            "sceNpEntitlementAccessRequestConsumeUnifiedEntitlement",
            signed_out,
        ),
        (
            "69u+XqsoNd0",
            "sceNpEntitlementAccessPollConsumeEntitlement",
            signed_out,
        ),
        (
            "HFcQl9TMcFQ",
            "sceNpEntitlementAccessAbortRequest",
            no_request,
        ),
        (
            "Z0eQj8m7XA8",
            "sceNpEntitlementAccessDeleteRequest",
            no_request,
        ),
    ];
    for (nid, name, function) in rows {
        let state = Arc::clone(&state);
        let call = move |args: &dyn Args| {
            let mut held = state
                .lock()
                .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))?;
            function(args, &mut held).map(Value::Integer)
        };
        registry.register(LIB, nid, name, Arc::new(call))?;
    }
    Ok(())
}

fn value(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// NOT_INITIALIZED before `Initialize`, else none.
fn ready(state: &State) -> Option<u64> {
    (!state.initialized).then_some(NOT_INITIALIZED)
}

fn initialize(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    let (init, boot) = (value(args, 0), value(args, 1));
    if state.initialized {
        return Ok(ALREADY_INITIALIZED);
    }
    if init == 0 || boot == 0 {
        return Ok(PARAMETER);
    }
    let mut reserved = [0; PARAMETER_BYTES];
    args.read_memory(init, &mut reserved)?;
    if reserved.iter().any(|byte| *byte != 0) {
        return Ok(PARAMETER);
    }
    args.write_memory(boot, &[0; PARAMETER_BYTES])?;
    state.initialized = true;
    Ok(0)
}

fn trials(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    if let Some(code) = ready(state) {
        return Ok(code);
    }
    let flag = value(args, 0);
    if flag == 0 {
        return Ok(PARAMETER);
    }
    args.write_memory(flag, &0u32.to_le_bytes())?;
    Ok(0)
}

/// `(service, list, count, u32 *hits)`.
fn list(args: &dyn Args, _: &mut State) -> Result<u64, RegistryError> {
    let (records, count, hits) = (value(args, 1), value(args, 2) as u32, value(args, 3));
    if hits == 0 || (records == 0 && count != 0) {
        return Ok(PARAMETER);
    }
    args.write_memory(hits, &0u32.to_le_bytes())?;
    if count != 0 {
        args.write_memory(records, &vec![0; count as usize * RECORD_BYTES])?;
    }
    Ok(0)
}

/// `(service, label *, info *)`.
fn info(args: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    let (label, record) = (value(args, 1), value(args, 2));
    if label == 0 || record == 0 {
        return Ok(PARAMETER);
    }
    let mut bytes = [0; LABEL_BYTES];
    args.read_memory(label, &mut bytes)?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(LABEL_BYTES);
    if state.asked.insert(bytes[..end].to_vec()) {
        let name = String::from_utf8_lossy(&bytes[..end]);
        eprintln!("psxrs: the title asked for add-on {name:?}; none is installed");
    }
    args.write_memory(record, &[0; RECORD_BYTES])?;
    Ok(NO_ENTITLEMENT)
}

fn signed_out(_: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    Ok(ready(state).unwrap_or(SIGNED_OUT))
}

fn no_request(_: &dyn Args, state: &mut State) -> Result<u64, RegistryError> {
    Ok(ready(state).unwrap_or(REQUEST_NOT_FOUND))
}
