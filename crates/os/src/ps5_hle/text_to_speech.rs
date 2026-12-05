//! libSceTextToSpeech2: the console's speech for accessibility. psxrs has no speech engine,
//! so it answers as a console without the service does: every call is EOPNOTSUPP, starting
//! with `Initialize`, and a title goes on without speech. Nothing is accepted and then
//! dropped: `Speak` is never answered as done. A title that reads its status gets the same
//! answer and nothing is written.
//!
//! reference-matched: AnyPS5 `libSceTextToSpeech2/Export.cpp` (each of these seven is
//! `SCE_KERNEL_ERROR_EOPNOTSUPP`, 0x8002002d). rps5e (`ps5hle/text_to_speech2.rs`) instead
//! accepts text and reports it spoken, which psxrs's rules forbid (nothing is spoken).

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const LIB: &str = "libSceTextToSpeech2";
const NOT_SUPPORTED: u64 = 0x8002_002d;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let rows = [
        ("UOjiprYwVNw", "sceTextToSpeech2Initialize"),
        ("X0HZNbSiqyg", "sceTextToSpeech2Open"),
        ("8ntsRd07EQA", "sceTextToSpeech2Speak"),
        ("2jiIxUmcsGo", "sceTextToSpeech2Cancel"),
        ("08JSg9p6bgQ", "sceTextToSpeech2GetSpeechStatus"),
        ("t4e879M-cSw", "sceTextToSpeech2Close"),
        ("SoWHuVW0gpU", "sceTextToSpeech2Terminate"),
    ];
    for (nid, name) in rows {
        let call = |_: &dyn crate::Args| Ok(Value::Integer(NOT_SUPPORTED));
        registry.register(LIB, nid, name, Arc::new(call))?;
    }
    Ok(())
}
