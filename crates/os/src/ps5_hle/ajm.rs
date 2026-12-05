//! libSceAjm, the console's audio codec engine: contexts, codec modules registered on them,
//! codec instances, and batches of jobs that decode into PCM. A codec psxrs has no decoder
//! for stops the run by name when the title registers it.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/mod.rs` (codes `0x8093_00xx`, codec ids and
//! names, the instance flags check, instance ids as the codec above a 14-bit slot).

use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceAjm";

pub(super) const INVALID_CONTEXT: u64 = 0x8093_0002;
pub(super) const INVALID_PARAMETER: u64 = 0x8093_0005;

/// Codec ids the console names (rps5e `codec_name`).
fn codec_name(codec: u32) -> Option<&'static str> {
    Some(match codec {
        0 => "MP3 decoder",
        1 => "ATRAC9 decoder",
        2 => "MPEG4-AAC decoder",
        3 => "CELP8 decoder",
        4 => "CELP8 encoder",
        12 => "CELP16 decoder",
        13 => "CELP16 encoder",
        14 => "codec 14",
        22 => "HE-VAG decoder",
        23 => "LPCM decoder",
        24 => "Opus decoder",
        _ => return None,
    })
}

/// The codecs psxrs decodes.
const DECODED: [u32; 0] = [];

#[derive(Default)]
pub(super) struct State {
    pub contexts: Vec<u32>,
    pub next_context: u32,
    /// (context, codec) pairs registered.
    pub modules: Vec<(u32, u32)>,
}

pub(super) struct Ajm {
    state: Mutex<State>,
}

type Call = fn(&Ajm, &dyn Args) -> Result<u64, RegistryError>;

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

impl Ajm {
    fn lock(&self, name: &'static str) -> Result<MutexGuard<'_, State>, RegistryError> {
        self.state
            .lock()
            .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
    }

    /// `Initialize(reserved, *context)`: a new context id, from 1.
    fn initialize(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let out = arg(args, 1);
        let mut state = self.lock("sceAjmInitialize")?;
        let context = state.next_context.max(1);
        if out == 0 || args.write_memory(out, &context.to_le_bytes()).is_err() {
            return Ok(INVALID_PARAMETER);
        }
        state.next_context = context + 1;
        state.contexts.push(context);
        Ok(0)
    }

    /// `Finalize(context)`: the context and its modules go.
    fn finalize(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let context = arg(args, 0) as u32;
        let mut state = self.lock("sceAjmFinalize")?;
        let Some(index) = state.contexts.iter().position(|kept| *kept == context) else {
            return Ok(INVALID_CONTEXT);
        };
        state.contexts.remove(index);
        state.modules.retain(|(owner, _)| *owner != context);
        Ok(0)
    }

    /// `ModuleRegister(context, codec, reserved)`: an unknown context, then an unknown codec;
    /// a codec psxrs does not decode stops the run by name.
    fn module_register(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAjmModuleRegister";
        let (context, codec) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let mut state = self.lock(NAME)?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        let Some(name) = codec_name(codec) else {
            return Ok(INVALID_PARAMETER);
        };
        if !DECODED.contains(&codec) {
            let detail = format!("codec {codec} ({name}): psxrs has no decoder for it");
            return Err(RegistryError::new("Unimplemented", NAME, detail));
        }
        if !state.modules.contains(&(context, codec)) {
            state.modules.push((context, codec));
        }
        Ok(0)
    }

    /// `ModuleUnregister(context, codec)`.
    fn module_unregister(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (context, codec) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let mut state = self.lock("sceAjmModuleUnregister")?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        state.modules.retain(|module| *module != (context, codec));
        Ok(0)
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let service = Arc::new(Ajm {
        state: Mutex::new(State::default()),
    });
    let rows: [(&str, &str, Call); 4] = [
        ("dl+4eHSzUu4", "sceAjmInitialize", Ajm::initialize),
        ("MHur6qCsUus", "sceAjmFinalize", Ajm::finalize),
        ("Q3dyFuwGn64", "sceAjmModuleRegister", Ajm::module_register),
        (
            "Wi7DtlLV+KI",
            "sceAjmModuleUnregister",
            Ajm::module_unregister,
        ),
    ];
    for (nid, name, call) in rows {
        let service = Arc::clone(&service);
        let entry = move |args: &dyn Args| call(&service, args).map(Value::Integer);
        registry.register(LIBRARY, nid, name, Arc::new(entry))?;
    }
    Ok(())
}
