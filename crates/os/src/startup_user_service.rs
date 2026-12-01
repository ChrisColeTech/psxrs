mod events;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const INVALID_ARGUMENT: u64 = 0x8096_0005;
const NOT_INITIALIZED: u64 = 0x8096_0002;
const NO_EVENT: u64 = 0x8096_0007;
const INVALID_USER_ID: u32 = 0xFFFF_FFFF;
const INITIAL_USER_ID: u32 = 0x1000_0000;
const LOGIN_USERS: usize = 4;
const PRIORITY_BYTES: usize = 4;
const UNKNOWN_USER: u64 = 0x8096_0105;
const BUFFER_TOO_SHORT: u64 = 0x8096_000a;
const USER_NAME_LENGTH: usize = 16;
const INITIAL_USER_NAME: &[u8] = b"Player";
/// `strncpy` pads the whole buffer; this bounds the padding a guest size can ask for.
const NAME_BUFFER_LIMIT: u64 = 4096;

#[derive(Default)]
struct UserService {
    initialized: AtomicBool,
    login_reported: AtomicBool,
    priority: Mutex<i32>,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(UserService::default());
    events::register(registry, &state)?;
    let init_state = Arc::clone(&state);
    registry.register(
        "libSceUserService",
        "j3YMu1MVNNo",
        "sceUserServiceInitialize",
        Arc::new(move |args| {
            let pointer = args.integer(0).unwrap_or(0);
            let mut priority = init_state.priority.lock().map_err(|_| {
                RegistryError::new("sceUserServiceInitialize", "state", "lock poisoned")
            })?;
            if pointer != 0 && read_priority(args, pointer, &mut priority).is_err() {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            init_state.initialized.store(true, Ordering::SeqCst);
            Ok(Value::Integer(0))
        }),
    )?;
    // The initial user's login is reported once, then NO_EVENT; Terminate ends the session.
    // reference-matched: AnyPS5-ps4 `libSceUserService/Export.cpp:72-90,179-184`, shadPS4Plus
    // `system/userservice.cpp:108-121`, `userservice.h:50-58`, `userservice_error.h`.
    let event_state = Arc::clone(&state);
    registry.register_with_arity(
        "libSceUserService",
        "yH17Q6NWtVg",
        "sceUserServiceGetEvent",
        1,
        Arc::new(move |args| {
            let output = args.integer(0).unwrap_or(0);
            if !event_state.initialized.load(Ordering::SeqCst) {
                return Ok(Value::Integer(NOT_INITIALIZED));
            }
            if output == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            if event_state.login_reported.swap(true, Ordering::SeqCst) {
                return Ok(Value::Integer(NO_EVENT));
            }
            let mut event = [0u8; 8];
            event[4..].copy_from_slice(&INITIAL_USER_ID.to_le_bytes());
            args.write_memory(output, &event)?;
            Ok(Value::Integer(0))
        }),
    )?;
    let end_state = Arc::clone(&state);
    registry.register_with_arity(
        "libSceUserService",
        "bwFjS+bX9mA",
        "sceUserServiceTerminate",
        0,
        Arc::new(move |_| {
            let was = end_state.initialized.swap(false, Ordering::SeqCst);
            Ok(Value::Integer(if was { 0 } else { NOT_INITIALIZED }))
        }),
    )?;
    registry.register(
        "libSceUserService",
        "CdWp0oHWGr0",
        "sceUserServiceGetInitialUser",
        Arc::new(|args| {
            let output = args.integer(0).unwrap_or(0);
            if output == 0
                || args
                    .write_memory(output, &INITIAL_USER_ID.to_le_bytes())
                    .is_err()
            {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libSceUserService",
        "fPhymKNvK-A",
        "sceUserServiceGetLoginUserIdList",
        Arc::new(|args| {
            let output = args.integer(0).unwrap_or(0);
            let list = login_user_id_list();
            if output == 0 || args.write_memory(output, &list).is_err() {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    // The initial user's color is 0 (blue); another user or a null output is an invalid argument.
    // reference-matched: AnyPS5-ps4 `libSceUserService/Export.cpp:213-219`, shadPS4Plus
    // `src/core/libraries/system/userservice.cpp:1044-1053`, `userservice.h:44`.
    registry.register(
        "libSceUserService",
        "lUoqwTQu4Go",
        "sceUserServiceGetUserColor",
        Arc::new(|args| {
            let user = args.integer(0).unwrap_or(0) as u32;
            let output = args.integer(1).unwrap_or(0);
            if output == 0 || user != INITIAL_USER_ID {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            args.write_memory(output, &0u32.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )?;
    // The initial user's name, NUL-padded to `size`; a buffer shorter than 17 bytes is zeroed and
    // refused. reference-matched: AnyPS5-ps4 `libSceUserService/Export.cpp:128-141`,
    // `UserService.hpp:23-26`.
    registry.register(
        "libSceUserService",
        "1xxcMiGu2fo",
        "sceUserServiceGetUserName",
        Arc::new(|args| {
            let user = args.integer(0).unwrap_or(0) as u32;
            let (output, size) = (args.integer(1).unwrap_or(0), args.integer(2).unwrap_or(0));
            if output == 0 {
                return Ok(Value::Integer(INVALID_ARGUMENT));
            }
            if user != INITIAL_USER_ID {
                return Ok(Value::Integer(UNKNOWN_USER));
            }
            let size = size.min(NAME_BUFFER_LIMIT) as usize;
            let mut name = vec![0u8; size];
            if size < USER_NAME_LENGTH + 1 {
                args.write_memory(output, &name)?;
                return Ok(Value::Integer(BUFFER_TOO_SHORT));
            }
            name[..INITIAL_USER_NAME.len()].copy_from_slice(INITIAL_USER_NAME);
            args.write_memory(output, &name)?;
            Ok(Value::Integer(0))
        }),
    )
}

fn login_user_id_list() -> [u8; LOGIN_USERS * 4] {
    let mut list = [0u8; LOGIN_USERS * 4];
    for slot in 0..LOGIN_USERS {
        let id = if slot == 0 {
            INITIAL_USER_ID
        } else {
            INVALID_USER_ID
        };
        list[slot * 4..slot * 4 + 4].copy_from_slice(&id.to_le_bytes());
    }
    list
}

fn read_priority(args: &dyn Args, pointer: u64, priority: &mut i32) -> Result<(), RegistryError> {
    let mut bytes = [0u8; PRIORITY_BYTES];
    args.read_memory(pointer, &mut bytes)?;
    *priority = i32::from_le_bytes(bytes);
    Ok(())
}
