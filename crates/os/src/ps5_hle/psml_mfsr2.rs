//! libScePsml's MFSR2 (the PS5 Pro's machine-learning upscaler, PSSR) on the console psxrs
//! models, a base PS5 (`sceKernelHasTrinityMode` 0, `sceAgcGetIsTrinityMode` false): there the
//! library never initializes. `scePsmlMfsr2Init` answers UNSUPPORTED_CONSOLE, and every other
//! call NOT_INITIALIZED without reading its arguments; a title then renders without it, as it
//! does on a base console.
//!
//! **The choice (W-GTA6 imports, batch 13).** The brief allowed a real upscaler or an honest
//! pass-through scaler behind `GetDispatchPackets`. Both would tell the title it runs on a PS5
//! Pro while every other query says it does not, and a title that sees PSSR succeed may choose
//! Pro-only rendering paths. The base console's answer is the console's own, so it is used;
//! serving the Pro (with this library for real) is a console-model change, not an import.
//!
//! reference-matched: rps5e `ps5hle/src/psml.rs:313-357` (the codes `0x8a8a0012` and
//! `0x8a8a0001`, from the firmware's library disassembled; the nine NIDs and names).

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const LIB: &str = "libScePsml_mfsr2";
const NOT_INITIALIZED: u64 = 0x8a8a_0001;
const UNSUPPORTED_CONSOLE: u64 = 0x8a8a_0012;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIB,
        "o+NM86gEwFE",
        "scePsmlMfsr2Init",
        0,
        Arc::new(|_| Ok(Value::Integer(UNSUPPORTED_CONSOLE))),
    )?;
    for (nid, name) in [
        (
            "1ic5q-kdOsc",
            "scePsmlMfsr2GetSharedResourcesInitRequirement",
        ),
        ("gMduXCLYrNg", "scePsmlMfsr2CreateSharedResources"),
        ("0GAw7SmkwII", "scePsmlMfsr2ReleaseSharedResources"),
        ("5z2gBlqxJ+0", "scePsmlMfsr2GetContextInitRequirement"),
        ("m9JLPc3wOQw", "scePsmlMfsr2CreateContext"),
        ("lrJwpLjKXRc", "scePsmlMfsr2GetDispatchPackets"),
        ("ZLL31lzzxr4", "scePsmlMfsr2GetDispatchPacketsSizeInDwords"),
        ("Kyy1baXgaVU", "scePsmlMfsr2ReleaseContext"),
    ] {
        registry.register(
            LIB,
            nid,
            name,
            Arc::new(|_| Ok(Value::Integer(NOT_INITIALIZED))),
        )?;
    }
    Ok(())
}
