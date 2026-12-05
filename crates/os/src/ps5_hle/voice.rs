//! libSceVoice, as far as a title that never initializes it reaches: GTA VI imports `Start`,
//! `DeletePort` and `GetBitRate` but not `sceVoiceInit` (nor a port's creation), so the
//! library is never initialized and each answers NOT_INITIALIZED, its first check, before
//! reading any argument. Serving `sceVoiceInit` (with ports and the started state) is owed when
//! a title imports it.
//!
//! reference-matched: AnyPS5 `libSceVoice/Export.cpp:25-30,142-145,236-239,266-269`
//! (NOT_INITIALIZED `0x804e0801` first in all three) and rps5e `audio/voice.rs:246,372-377`
//! (the same code for Start before Init).

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceVoice";
const NOT_INITIALIZED: u64 = 0x804e_0801;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for (nid, name, arity) in [
        ("54phPH2LZls", "sceVoiceStart", 1),
        ("b7kJI+nx2hg", "sceVoiceDeletePort", 1),
        ("cJLufzou6bc", "sceVoiceGetBitRate", 2),
    ] {
        registry.register_with_arity(
            LIB,
            nid,
            name,
            arity,
            Arc::new(|_| Ok(Value::Integer(NOT_INITIALIZED))),
        )?;
    }
    Ok(())
}
