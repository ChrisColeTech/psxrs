//! `sceAppContentGetAddcontInfo(label, entitlement, info)` and
//! `sceAppContentGetEntitlementKey(label, entitlement, key)`: this runtime installs no
//! additional content (`sceAppContentGetAddcontInfoList` reports none), so a title has no
//! entitlement to any. A null entitlement or output is PARAMETER, and otherwise both are
//! DRM_NO_ENTITLEMENT. Nothing is written.
//!
//! reference-matched: shadPS4Plus `app_content/app_content.cpp:199-223,253-273` and rps5e
//! `ps5hle/src/app_content.rs:265-280` for both; PS4Recomp `libSceAppContent/
//! ps4_app_content.c:494-508,544-557` for both, and AnyPS5-ps4 `libSceAppContent/
//! Export.cpp:90-96` for the first (they answer NOT_INITIALIZED before Initialize, and the
//! first two do not look).
//!
//! **Stops by name:** a call before Initialize. **Not checked**, because only one reference does
//! each: PS4Recomp limits the service label, and AnyPS5-ps4 checks the entitlement's letters
//! (it has no key call). **Not added:** `sceAppContentAddcontMount` (NOT_FOUND in shadPS4Plus,
//! PS4Recomp and AnyPS5-ps4, and DRM_NO_ENTITLEMENT in rps5e) and `...AddcontUnmount` (they
//! all differ).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::PARAMETER;
use crate::{Registry, RegistryError, Value};

const LIBRARY: &str = "libSceAppContent";
const NO_ENTITLEMENT: u64 = 0x80d9_0007;

pub(super) fn register(
    registry: &mut Registry,
    initialized: &Arc<AtomicBool>,
) -> Result<(), RegistryError> {
    for (nid, name) in [
        ("m47juOmH0VE", "sceAppContentGetAddcontInfo"),
        ("XTWR0UXvcgs", "sceAppContentGetEntitlementKey"),
    ] {
        let initialized = Arc::clone(initialized);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            3,
            Arc::new(move |args| {
                if !initialized.load(Ordering::SeqCst) {
                    let detail = "before sceAppContentInitialize, which the references differ on";
                    return Err(RegistryError::new("Unimplemented", name, detail));
                }
                let null = |index| args.integer(index).unwrap_or(0) == 0;
                Ok(Value::Integer(if null(1) || null(2) {
                    PARAMETER
                } else {
                    NO_ENTITLEMENT
                }))
            }),
        )?;
    }
    Ok(())
}
