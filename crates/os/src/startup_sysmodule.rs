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

/// The PS5's public module ids, which a PS5 title may load. reference-matched: AnyPS5
/// `libSceSysmodule/ModuleTable.hpp` `kPublicModuleIds` (its `sceSysmoduleLoadModule` takes
/// these and refuses others); GTA VI loads 0x10f at start.
const PS5_PUBLIC: [u16; 141] = [
    0x0005, 0x0006, 0x0007, 0x000b, 0x0017, 0x0019, 0x001a, 0x001b, 0x001c, 0x001e, 0x0021, 0x002c,
    0x0038, 0x0081, 0x0083, 0x0084, 0x0085, 0x0088, 0x008a, 0x008b, 0x008c, 0x008d, 0x0095, 0x0096,
    0x0098, 0x0099, 0x009a, 0x009b, 0x009c, 0x009d, 0x009f, 0x00a0, 0x00a4, 0x00a5, 0x00a6, 0x00a7,
    0x00a8, 0x00a9, 0x00ab, 0x00ac, 0x00ad, 0x00ae, 0x00b4, 0x00b6, 0x00b7, 0x00b9, 0x00ba, 0x00bc,
    0x00bd, 0x00be, 0x00c0, 0x00c1, 0x00c2, 0x00c4, 0x00c6, 0x00c7, 0x00c8, 0x00c9, 0x00cc, 0x00cd,
    0x00ce, 0x00cf, 0x00d0, 0x00d1, 0x00d2, 0x00d3, 0x00d4, 0x00d5, 0x00d6, 0x00d8, 0x00da, 0x00de,
    0x00e1, 0x00e2, 0x00e3, 0x00e4, 0x00e5, 0x00e7, 0x00e9, 0x00ee, 0x00ef, 0x00f0, 0x00f1, 0x00fa,
    0x00fb, 0x00fe, 0x00ff, 0x0103, 0x0104, 0x0105, 0x0106, 0x0107, 0x010a, 0x010b, 0x010c, 0x010d,
    0x010e, 0x010f, 0x0110, 0x0111, 0x0112, 0x0113, 0x0114, 0x0115, 0x0116, 0x0117, 0x011a, 0x011b,
    0x011c, 0x011d, 0x011e, 0x011f, 0x0120, 0x0121, 0x0122, 0x0123, 0x0124, 0x0125, 0x0126, 0x0127,
    0x0128, 0x0129, 0x012a, 0x012b, 0x012c, 0x012d, 0x012e, 0x012f, 0x0130, 0x0132, 0x0133, 0x0134,
    0x0135, 0x0136, 0x0137, 0x0138, 0x0139, 0x013a, 0x013b, 0x013c, 0x013d,
];

/// Whether `id` is a system module in the sourced tables: the PS4's (`data/ps4_sysmodules.tsv`,
/// taken from shadPS4Plus `src/core/libraries/system/sysmodule.h:15-169`) or the PS5's public
/// ids. Loading one records it; its library's functions are the HLE's, each implemented or
/// refused by name when called.
fn known(id: u16) -> bool {
    PS5_PUBLIC.contains(&id)
        || MODULES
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
