//! libSceAcm, the console's audio DSP: contexts, and batches of DSP jobs (forward FFTs and the
//! partitioned convolution reverb) that the title builds in a batch buffer and starts with
//! `BatchStartBuffers`. psxrs keeps each job on the host, by the batch buffer and the record's
//! offset, and runs a buffer's jobs in order when it starts (`batch`, `run`); every job has
//! finished, its outputs written, when the start returns, so a wait finds it done.
//!
//! reference-matched: AnyPS5 `libSceAcm/Export.cpp` (codes `0x8194_00xx`; the checks and the
//! record sizes of the job builders; the reverb's input ring); rps5e `ps5hle/audio/acm.rs`
//! (contexts from 1). Neither runs a job: what the jobs compute is settled from GTA VI's own
//! use of them (`fft`, `reverb`, docs/waves/GTA6.md batch 10).

mod batch;
mod dsp;
mod fft;
mod filters;
mod guest;
mod reverb;
mod run;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceAcm";

pub(super) const BAD_CONTEXT: u64 = 0x8194_0002;
pub(super) const BAD_POINTER: u64 = 0x8194_0006;
pub(super) const BATCH_FULL: u64 = 0x8194_0009;
pub(super) const ALIGNMENT: u64 = 0x8194_000a;

#[derive(Default)]
pub(super) struct State {
    contexts: Vec<u32>,
    next_context: u32,
    /// Jobs not yet started, by batch buffer, then by the offset of their first record.
    pending: HashMap<u64, BTreeMap<u64, run::Job>>,
    /// The last batch id given out (each batch has finished when its start returns).
    next_batch: u32,
    dsp: dsp::Transforms,
}

pub(super) struct Acm {
    state: Mutex<State>,
}

type Call = fn(&Acm, &dyn Args) -> Result<u64, RegistryError>;

fn arg(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

impl Acm {
    fn new() -> Self {
        Self {
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self, name: &'static str) -> Result<MutexGuard<'_, State>, RegistryError> {
        self.state
            .lock()
            .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
    }

    /// `ContextCreate(*context)`: a new context id, from 1.
    fn context_create(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let out = arg(args, 0);
        let mut state = self.lock("sceAcmContextCreate")?;
        let context = state.next_context.max(1);
        if out == 0 || args.write_memory(out, &context.to_le_bytes()).is_err() {
            return Ok(BAD_POINTER);
        }
        state.next_context = context + 1;
        state.contexts.push(context);
        Ok(0)
    }

    /// `ContextDestroy(context)`.
    fn context_destroy(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let context = arg(args, 0) as u32;
        let mut state = self.lock("sceAcmContextDestroy")?;
        let Some(index) = state.contexts.iter().position(|kept| *kept == context) else {
            return Ok(BAD_CONTEXT);
        };
        state.contexts.remove(index);
        Ok(0)
    }
}

const ROWS: [(&str, &str, Call); 6] = [
    ("ZIXln2K3XMk", "sceAcmContextCreate", Acm::context_create),
    ("jBgBjAj02R8", "sceAcmContextDestroy", Acm::context_destroy),
    ("8fe55ktlNVo", "sceAcmBatchStartBuffers", Acm::start_buffers),
    ("RLN3gRlXJLE", "sceAcmBatchWait", Acm::batch_wait),
    ("KovqaFbmtsM", "sceAcm_FFT", Acm::fft),
    (
        "u70oWo92SYQ",
        "sceAcm_ConvReverb_SharedInput",
        Acm::conv_reverb_shared_input,
    ),
];

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let service = Arc::new(Acm::new());
    for (nid, name, call) in ROWS {
        let service = Arc::clone(&service);
        let entry = move |args: &dyn Args| call(&service, args).map(Value::Integer);
        registry.register(LIBRARY, nid, name, Arc::new(entry))?;
    }
    Ok(())
}
