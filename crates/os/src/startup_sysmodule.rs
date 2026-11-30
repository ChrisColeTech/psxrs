use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x805a_1000;
const UNLOADED: u64 = 0x805a_1001;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let loaded = Arc::new(Mutex::new(BTreeMap::<u16, u32>::new()));
    let load_state = Arc::clone(&loaded);
    registry.register(
        "libSceSysmodule",
        "g8cM39EUZ6o",
        "sceSysmoduleLoadModule",
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u16;
            if id == 0 {
                return Ok(Value::Integer(INVALID));
            }
            validate(id, "sceSysmoduleLoadModule")?;
            let mut modules = load_state.lock().map_err(|_| {
                RegistryError::new("sceSysmoduleLoadModule", "state", "lock poisoned")
            })?;
            *modules.entry(id).or_default() += 1;
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libSceSysmodule",
        "eR2bZFAAU0Q",
        "sceSysmoduleUnloadModule",
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u16;
            if id == 0 {
                return Ok(Value::Integer(INVALID));
            }
            validate(id, "sceSysmoduleUnloadModule")?;
            let mut modules = loaded.lock().map_err(|_| {
                RegistryError::new("sceSysmoduleUnloadModule", "state", "lock poisoned")
            })?;
            let Some(count) = modules.get_mut(&id).filter(|count| **count != 0) else {
                return Ok(Value::Integer(UNLOADED));
            };
            *count -= 1;
            Ok(Value::Integer(0))
        }),
    )
}

fn validate(id: u16, function: &'static str) -> Result<(), RegistryError> {
    if id != 0x00a4 {
        return Err(RegistryError::new(
            "Unimplemented",
            format!("{function}:module {id:#x}"),
            "module identity is not in the sourced table subset",
        ));
    }
    Ok(())
}
