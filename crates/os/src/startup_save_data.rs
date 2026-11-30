use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

#[derive(Default)]
struct SaveData {
    initialized: AtomicBool,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(SaveData::default());
    registry.register(
        "libSceSaveData",
        "ZkZhskCPXFw",
        "sceSaveDataInitialize",
        Arc::new(move |_| {
            state.initialized.store(true, Ordering::SeqCst);
            Ok(Value::Integer(0))
        }),
    )
}
