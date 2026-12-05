//! libSceAjm, the console's audio codec engine: contexts, codec modules registered on them,
//! codec instances, and batches of jobs that decode into PCM. Jobs are kept per batch buffer
//! as the title adds them and run, in order, when the batch starts (`batch`, `run`); MP3 and
//! Opus decode through the host's decoders (`host`). A codec psxrs has no decoder for
//! stops the run by name when the title registers it.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/mod.rs` (codes `0x8093_00xx`, codec ids and
//! names, the instance flags check, instance ids as the codec above a 14-bit slot).

mod batch;
pub(crate) mod host;
mod instances;
mod jobs;
mod modules;
mod mp3;
mod mpeg_header;
mod opus;
mod run;
mod stream;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value};
use host::CodecHost;

const LIBRARY: &str = "libSceAjm";

pub(super) const INVALID_CONTEXT: u64 = 0x8093_0002;
pub(super) const INVALID_BATCH: u64 = 0x8093_0004;
pub(super) const INVALID_PARAMETER: u64 = 0x8093_0005;
pub(super) const INVALID_FLAGS: u64 = 0x8093_000c;
pub(super) const JOB_CREATION: u64 = 0x8093_0012;

const MP3: u32 = 0;
const OPUS: u32 = 24;

/// Codec ids the console names (rps5e `codec_name`).
fn codec_name(codec: u32) -> Option<&'static str> {
    Some(match codec {
        MP3 => "MP3 decoder",
        1 => "ATRAC9 decoder",
        2 => "MPEG4-AAC decoder",
        3 => "CELP8 decoder",
        4 => "CELP8 encoder",
        12 => "CELP16 decoder",
        13 => "CELP16 encoder",
        14 => "codec 14",
        22 => "HE-VAG decoder",
        23 => "LPCM decoder",
        OPUS => "Opus decoder",
        _ => return None,
    })
}

/// The codecs psxrs decodes.
const DECODED: [u32; 2] = [MP3, OPUS];

#[derive(Default)]
pub(super) struct State {
    pub contexts: Vec<u32>,
    pub next_context: u32,
    /// (context, codec) pairs registered.
    pub modules: Vec<(u32, u32)>,
    instances: HashMap<u32, instances::Instance>,
    next_slot: u32,
    batches: batch::Batches,
}

pub(super) struct Ajm {
    state: Mutex<State>,
    host: Arc<dyn CodecHost>,
}

type Call = fn(&Ajm, &dyn Args) -> Result<u64, RegistryError>;

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

impl Ajm {
    fn new(host: Arc<dyn CodecHost>) -> Self {
        Self {
            state: Mutex::new(State::default()),
            host,
        }
    }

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

    /// `Finalize(context)`: the context, its modules and its instances go.
    fn finalize(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let context = arg(args, 0) as u32;
        let mut state = self.lock("sceAjmFinalize")?;
        let Some(index) = state.contexts.iter().position(|kept| *kept == context) else {
            return Ok(INVALID_CONTEXT);
        };
        state.contexts.remove(index);
        state.modules.retain(|(owner, _)| *owner != context);
        state
            .instances
            .retain(|_, instance| instance.context != context);
        Ok(0)
    }
}

const ROWS: [(&str, &str, Call); 13] = [
    ("dl+4eHSzUu4", "sceAjmInitialize", Ajm::initialize),
    ("MHur6qCsUus", "sceAjmFinalize", Ajm::finalize),
    ("Q3dyFuwGn64", "sceAjmModuleRegister", Ajm::module_register),
    (
        "Wi7DtlLV+KI",
        "sceAjmModuleUnregister",
        Ajm::module_unregister,
    ),
    ("AxoDrINp4J8", "sceAjmInstanceCreate", Ajm::instance_create),
    (
        "RbLbuKv8zho",
        "sceAjmInstanceDestroy",
        Ajm::instance_destroy,
    ),
    (
        "MmpF1XsQiHw",
        "sceAjmBatchInitialize",
        Ajm::batch_initialize,
    ),
    ("5tOfnaClcqM", "sceAjmBatchStart", Ajm::batch_start),
    ("-qLsfDAywIY", "sceAjmBatchWait", Ajm::batch_wait),
    (
        "ezM2OhNxzck",
        "sceAjmBatchJobInitialize",
        Ajm::job_initialize,
    ),
    ("uJ3m8INuikg", "sceAjmBatchJobClearContext", Ajm::job_clear),
    ("39WxhR-ePew", "sceAjmBatchJobDecode", Ajm::job_decode),
    (
        "SJ3i0DXP8vg",
        "sceAjmBatchJobDecodeSplit",
        Ajm::job_decode_split,
    ),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    register_with(registry, host::host())
}

fn register_with(registry: &mut Registry, host: Arc<dyn CodecHost>) -> Result<(), RegistryError> {
    let service = Arc::new(Ajm::new(host));
    for (nid, name, call) in ROWS {
        let service = Arc::clone(&service);
        let entry = move |args: &dyn Args| call(&service, args).map(Value::Integer);
        registry.register(LIBRARY, nid, name, Arc::new(entry))?;
    }
    Ok(())
}
