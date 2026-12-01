//! libSceSaveData's session: `sceSaveDataInitialize`, `sceSaveDataInitialize2` and
//! `sceSaveDataInitialize3` are one operation (their parameter is reserved): each opens the
//! library's session and returns 0. Mounting and the save directories belong to the saves slice
//! and stay unimplemented by name. reference-matched: shadPS4Plus
//! `src/core/libraries/save_data/savedata.cpp:1187-1203,1808-1810`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

#[derive(Default)]
struct SaveData {
    initialized: AtomicBool,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(SaveData::default());
    for (nid, name) in [
        ("ZkZhskCPXFw", "sceSaveDataInitialize"),
        ("l1NmDeDpNGU", "sceSaveDataInitialize2"),
        ("TywrFKCoLGY", "sceSaveDataInitialize3"),
    ] {
        let state = Arc::clone(&state);
        registry.register(
            "libSceSaveData",
            nid,
            name,
            Arc::new(move |_| {
                state.initialized.store(true, Ordering::SeqCst);
                Ok(Value::Integer(0))
            }),
        )?;
    }
    Ok(())
}
