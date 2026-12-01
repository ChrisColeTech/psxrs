//! libSceNpMatching2's callbacks and requests on a console that is offline. No context ever
//! starts, so no event ever reaches a callback and none is kept; a request is checked the
//! way the library checks it and then has nowhere to go.
//!
//! reference-matched: AnyPS5 `core/libs/prx/libSceNpMatching2/Export.cpp:74-93` (a
//! request's checks: started library, the request and the id output, then a server id or a
//! room id of 0, then the context), `:219-252` (leave room: no session; callbacks),
//! `:581-594` (connection status). A well-formed request on a live context is not
//! implemented in the reference either; here it stops by name.

use std::sync::Arc;

use crate::startup_np_matching2::{CONTEXT_NOT_FOUND, INVALID_ARGUMENT, LIB, NOT_INITIALIZED};
use crate::startup_np_matching2::{Shared, lock};
use crate::{Args, Registry, RegistryError, Value};

const INVALID_SERVER_ID: u64 = 0x8055_0c0c;
const INVALID_ROOM_ID: u64 = 0x8055_0c0f;
const SESSION_NOT_FOUND: u64 = 0x8055_0c3a;
const SIGNALING_NOT_INITIALIZED: u64 = 0x8055_0e01;
const STATUS_INACTIVE: u32 = 0;

/// What a request starts with: a 16-bit server id or a 64-bit room id.
#[derive(Clone, Copy)]
enum Leading {
    Server,
    Room,
}

/// The checks every request passes before it is sent; 0 when it is well formed and its
/// context exists.
fn check(args: &dyn Args, matching: &Shared, leading: Leading) -> u64 {
    let request = args.integer(1).unwrap_or(0);
    let matching = lock(matching);
    if !matching.initialized {
        return NOT_INITIALIZED;
    }
    if request == 0 || args.integer(3).unwrap_or(0) == 0 {
        return INVALID_ARGUMENT;
    }
    let mut raw = [0u8; 8];
    let (width, invalid) = match leading {
        Leading::Server => (2, INVALID_SERVER_ID),
        Leading::Room => (8, INVALID_ROOM_ID),
    };
    if args.read_memory(request, &mut raw[..width]).is_err() {
        return INVALID_ARGUMENT;
    }
    if u64::from_le_bytes(raw) == 0 {
        return invalid;
    }
    if matching.has(args.integer(0).unwrap_or(0)) {
        0
    } else {
        CONTEXT_NOT_FOUND
    }
}

pub(crate) fn register(registry: &mut Registry, matching: Shared) -> Result<(), RegistryError> {
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "fQQfP87I7hs",
        "sceNpMatching2RegisterContextCallback",
        2,
        Arc::new(move |_| {
            let started = lock(&shared).initialized;
            Ok(Value::Integer(if started { 0 } else { NOT_INITIALIZED }))
        }),
    )?;
    for (nid, name) in [
        ("p+2EnxmaAMM", "sceNpMatching2RegisterRoomEventCallback"),
        ("uBESzz4CQws", "sceNpMatching2RegisterRoomMessageCallback"),
        ("0UMeWRGnZKA", "sceNpMatching2RegisterSignalingCallback"),
    ] {
        let shared = Arc::clone(&matching);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            3,
            Arc::new(move |args| {
                let context = args.integer(0).unwrap_or(0);
                Ok(Value::Integer(lock(&shared).check(context)))
            }),
        )?;
    }
    for (nid, name, leading) in [
        (
            "rJNPJqDCpiI",
            "sceNpMatching2GetWorldInfoList",
            Leading::Server,
        ),
        (
            "q7GK98-nYSE",
            "sceNpMatching2SetRoomDataExternal",
            Leading::Room,
        ),
        (
            "S9D8JSYIrjE",
            "sceNpMatching2SetRoomDataInternal",
            Leading::Room,
        ),
        ("gQ6cUriNpgs", "sceNpMatching2JoinRoomA", Leading::Room),
        (
            "wUmwXZHaX1w",
            "sceNpMatching2SignalingGetPingInfo",
            Leading::Room,
        ),
    ] {
        let shared = Arc::clone(&matching);
        registry.register_with_arity(
            LIB,
            nid,
            name,
            4,
            Arc::new(move |args| match check(args, &shared, leading) {
                0 => {
                    let reason = "a request on a context that cannot have started";
                    Err(RegistryError::new(name, "request", reason))
                }
                refused => Ok(Value::Integer(refused)),
            }),
        )?;
    }
    let shared = Arc::clone(&matching);
    registry.register_with_arity(
        LIB,
        "BD6kfx442Do",
        "sceNpMatching2LeaveRoom",
        4,
        Arc::new(move |args| {
            // The user is in no room.
            let answer = match check(args, &shared, Leading::Room) {
                0 => SESSION_NOT_FOUND,
                refused => refused,
            };
            Ok(Value::Integer(answer))
        }),
    )?;
    registry.register_with_arity(
        LIB,
        "tHD5FPFXtu4",
        "sceNpMatching2SignalingGetConnectionStatus",
        6,
        Arc::new(move |args| {
            let context = args.integer(0).unwrap_or(0);
            let output = args.integer(3).unwrap_or(0);
            let answer = {
                let matching = lock(&matching);
                if !matching.initialized {
                    return Ok(Value::Integer(SIGNALING_NOT_INITIALIZED));
                }
                matching.check(context)
            };
            if output == 0 {
                let name = "sceNpMatching2SignalingGetConnectionStatus";
                return Err(RegistryError::new(name, "status", "a null output"));
            }
            if answer != 0 {
                return Ok(Value::Integer(answer));
            }
            // No peer is ever connected.
            let written = args.write_memory(output, &STATUS_INACTIVE.to_le_bytes());
            Ok(Value::Integer(if written.is_ok() {
                0
            } else {
                INVALID_ARGUMENT
            }))
        }),
    )
}
