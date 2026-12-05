//! libSceAppContent's session and additional-content list: `sceAppContentInitialize` checks its
//! parameters, zeroes the 40-byte boot parameter (no boot attribute) and opens the session once;
//! `sceAppContentGetAddcontInfoList` reports zero additional contents (this runtime installs
//! none), writing the hit count. Both refuse before Initialize.
//! reference-matched: AnyPS5-ps4 `core/libs/prx/libSceAppContent/Export.cpp:16-18,98-104,151-163`
//! (NOT_INITIALIZED, PARAMETER, BUSY; a second Initialize is BUSY, null parameters PARAMETER),
//! `core/libs/SceTypes.hpp:1811-1817` (boot parameter layout); shadPS4Plus
//! `app_content/app_content.cpp:225-251,280-294` (no add-on directory: zero contents; a null list
//! with a null count is PARAMETER).

mod addcont;
mod entitlements;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Registry, RegistryError, Value};

const NOT_INITIALIZED: u64 = 0x80d9_0001;
const PARAMETER: u64 = 0x80d9_0002;
const BUSY: u64 = 0x80d9_0003;
const BOOT_PARAMETER_SIZE: usize = 40;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let initialized = Arc::new(AtomicBool::new(false));
    entitlements::register(registry, &initialized)?;
    addcont::register(registry, &initialized)?;
    let open = Arc::clone(&initialized);
    registry.register_with_arity(
        "libSceAppContent",
        "R9lA82OraNs",
        "sceAppContentInitialize",
        2,
        Arc::new(move |args| {
            let (parameter, boot) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            if open.load(Ordering::SeqCst) {
                return Ok(Value::Integer(BUSY));
            }
            if parameter == 0 || boot == 0 {
                return Ok(Value::Integer(PARAMETER));
            }
            args.write_memory(boot, &[0; BOOT_PARAMETER_SIZE])?;
            open.store(true, Ordering::SeqCst);
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register_with_arity(
        "libSceAppContent",
        "xnd8BJzAxmk",
        "sceAppContentGetAddcontInfoList",
        4,
        Arc::new(move |args| {
            if !initialized.load(Ordering::SeqCst) {
                return Ok(Value::Integer(NOT_INITIALIZED));
            }
            let hits = args.integer(3).unwrap_or(0);
            if hits == 0 {
                return Ok(Value::Integer(PARAMETER));
            }
            args.write_memory(hits, &0u32.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}
