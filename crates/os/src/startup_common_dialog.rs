//! libSceCommonDialog: the system's dialog service is started once, and one dialog library
//! at a time holds it (`startup_dialogs.rs`).
//!
//! reference-matched: shadPS4Plus `system/commondialog.cpp:11-12, 88-102` (the two flags),
//! `commondialog.h:26-44` (codes).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

const ALREADY_SYSTEM_INITIALIZED: u64 = 0x80b8_0002;

/// Whether the dialog service is started, and whether a dialog library holds it.
#[derive(Default)]
pub(crate) struct CommonDialog {
    pub initialized: AtomicBool,
    pub used: AtomicBool,
    pub saves: std::sync::OnceLock<crate::startup_dialogs::SaveSession>,
}

pub(crate) fn register(registry: &mut Registry) -> Result<Arc<CommonDialog>, RegistryError> {
    let state = Arc::new(CommonDialog::default());
    let shared = Arc::clone(&state);
    registry.register(
        "libSceCommonDialog",
        "uoUpLGNkygk",
        "sceCommonDialogInitialize",
        Arc::new(move |_| {
            if shared.initialized.swap(true, Ordering::SeqCst) {
                return Ok(Value::Integer(ALREADY_SYSTEM_INITIALIZED));
            }
            Ok(Value::Integer(0))
        }),
    )?;
    Ok(state)
}
