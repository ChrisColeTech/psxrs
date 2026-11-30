use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x805a_1000;
const UNLOADED: u64 = 0x805a_1001;
const MODULES: &str = include_str!("../data/ps4_sysmodules.tsv");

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
    let query_state = Arc::clone(&loaded);
    // Loaded (0) while a load is outstanding, else NOT_LOADED; id 0 is INVALID (shadPS4Plus
    // `system/sysmodule.cpp:69-76`, `sysmodule_error.h`; shadPS4 answers 0 for every id, this
    // runtime answers from the loads it recorded).
    registry.register_with_arity(
        "libSceSysmodule",
        "fMP5NHUOaMk",
        "sceSysmoduleIsLoaded",
        1,
        Arc::new(move |args| {
            let id = args.integer(0).unwrap_or(0) as u16;
            if id == 0 {
                return Ok(Value::Integer(INVALID));
            }
            validate(id, "sceSysmoduleIsLoaded")?;
            let modules = query_state.lock().map_err(|_| {
                RegistryError::new("sceSysmoduleIsLoaded", "state", "lock poisoned")
            })?;
            let loaded = modules.get(&id).is_some_and(|count| *count != 0);
            Ok(Value::Integer(if loaded { 0 } else { UNLOADED }))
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

/// Whether `id` is a system module in the sourced table (`data/ps4_sysmodules.tsv`, taken from
/// shadPS4Plus `src/core/libraries/system/sysmodule.h:15-169`). Loading one records it; its
/// library's functions are the HLE's, each implemented or refused by name when called.
fn known(id: u16) -> bool {
    MODULES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').next()?.strip_prefix("0x"))
        .any(|value| u16::from_str_radix(value, 16) == Ok(id))
}

fn validate(id: u16, function: &'static str) -> Result<(), RegistryError> {
    if !known(id) {
        return Err(RegistryError::new(
            "Unimplemented",
            format!("{function}:module {id:#x}"),
            "module identity is not in the sourced table subset",
        ));
    }
    Ok(())
}
