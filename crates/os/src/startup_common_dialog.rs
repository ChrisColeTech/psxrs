use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

const ALREADY_SYSTEM_INITIALIZED: u64 = 0x80b8_0002;

#[derive(Default)]
struct CommonDialog {
    initialized: AtomicBool,
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = Arc::new(CommonDialog::default());
    registry.register(
        "libSceCommonDialog",
        "uoUpLGNkygk",
        "sceCommonDialogInitialize",
        Arc::new(move |_| {
            if state.initialized.swap(true, Ordering::SeqCst) {
                return Ok(Value::Integer(ALREADY_SYSTEM_INITIALIZED));
            }
            Ok(Value::Integer(0))
        }),
    )
}
