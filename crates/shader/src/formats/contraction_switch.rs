//! **Diagnostic, never for play** (docs/waves/D3.md). With `PSXRS_DIAG_NO_CONTRACTION_OFF` set,
//! no float operation carries `NoContraction`, in any stage or on the wave model. MoltenVK keeps
//! that decoration by calling an `[[clang::optnone]]` helper for every such operation; the
//! switch measures what those calls cost. Per-operation rounding is then the driver's: Metal's
//! safe math mode (`MVK_CONFIG_FAST_MATH_ENABLED=0`) fuses nothing, its fast mode may fuse.

use std::sync::OnceLock;

const SWITCH: &str = "PSXRS_DIAG_NO_CONTRACTION_OFF";

/// Whether float operations are left undecorated. The variable is read once.
pub(crate) fn off() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os(SWITCH).is_some())
}
