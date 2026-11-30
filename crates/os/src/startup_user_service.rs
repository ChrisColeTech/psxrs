use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value};

const INVALID_ARGUMENT: u64 = 0x8096_0005;
const INVALID_USER_ID: u32 = 0xFFFF_FFFF;
const INITIAL_USER_ID: u32 = 0x1000_0000;
const LOGIN_USERS: usize = 4;
const PRIORITY_BYTES: usize = 4;

#[derive(Default)]
struct UserService {
    initialized: AtomicBool,
    priority: Mutex<i32>,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(UserService::default());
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
