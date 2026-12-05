//! Contexts: `ResetParam`, `QueryMemory`, `Create`, `Destroy`, `SetAttributes`, `Push` and
//! `Advance`. The 0x40-byte param: maxPorts, maxObjectPorts, guaranteeObjectPorts,
//! queueDepth (0xc), numGrains (0x10), flags.
//!
//! - `ResetParam`: 256 ports, 256 objects, queue 4, 512 frames, flags 1 (rps5e; AnyPS5 has
//!   8 ports, queue 1 and 256 frames). `QueryMemory`: 0x10000 + queueDepth * 0x590 (rps5e).
//! - `Create`: 0 grains or depth take the defaults, more than 12,000 frames (250 ms) is
//!   INVALID_PARAM (AnyPS5 `MAX_GRAIN`), at most 16 contexts (rps5e); opens the context's
//!   stereo stream on the host. `Destroy` closes it with the context's ports.
//! - `SetAttributes`: a null list is INVALID_PARAM whatever the count (rps5e); each entry
//!   is read and kept by id; none changes the stereo mix (both references take them so).
//! - `Push`: the next grain of every port, mixed, written to the stream (`pace`).
//! - `Advance`: ends the grain: objects take attributes again.

use super::format::RATE;
use super::pace::Queue;
use super::state::Context;
use super::{
    AudioOut2, INVALID_PARAM, INVALID_POINTER, MEMORY_FAULT, NOT_READY, OUT_OF_RESOURCE, arg, read,
    u32_at, u64_at, write,
};
use crate::{Args, RegistryError};
use std::sync::{Arc, Mutex};

const PARAM_BYTES: usize = 0x40;
const ENTRY_BYTES: u64 = 0x18;
const DEFAULT_PORTS: u32 = 256;
const DEFAULT_DEPTH: u32 = 4;
const DEFAULT_FRAMES: u32 = 512;
const FRAMES_MAX: u32 = RATE / 4;
const CONTEXTS_MAX: usize = 16;
const MEMORY_BASE: u64 = 0x10000;
const MEMORY_PER_GRAIN: u64 = 0x590;

fn or_default(value: u32, default: u32) -> u32 {
    if value == 0 { default } else { value }
}

impl AudioOut2 {
    pub(super) fn reset_param(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let mut param = [0u8; PARAM_BYTES];
        let words = [
            DEFAULT_PORTS,
            DEFAULT_PORTS,
            0,
            DEFAULT_DEPTH,
            DEFAULT_FRAMES,
            1,
        ];
        for (index, word) in words.iter().enumerate() {
            param[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        Ok(if write(args, arg(args, 0), &param) {
            0
        } else {
            INVALID_POINTER
        })
    }

    pub(super) fn query_memory(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let Some(param) = read(args, arg(args, 0), PARAM_BYTES) else {
            return Ok(INVALID_POINTER);
        };
        let depth = u64::from(or_default(u32_at(&param, 0xc), DEFAULT_DEPTH));
        let size = MEMORY_BASE + depth * MEMORY_PER_GRAIN;
        Ok(if write(args, arg(args, 1), &size.to_le_bytes()) {
            0
        } else {
            INVALID_POINTER
        })
    }

    pub(super) fn context_create(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let out = arg(args, 3);
        let Some(param) = read(args, arg(args, 0), PARAM_BYTES).filter(|_| out != 0) else {
            return Ok(INVALID_POINTER);
        };
        let frames = or_default(u32_at(&param, 0x10), DEFAULT_FRAMES);
        if frames > FRAMES_MAX {
            return Ok(INVALID_PARAM);
        }
        let mut state = self.lock("sceAudioOut2ContextCreate")?;
        if state.contexts.len() == CONTEXTS_MAX {
            return Ok(OUT_OF_RESOURCE);
        }
        let handle = state.next_context.max(1);
        if !write(args, out, &handle.to_le_bytes()) {
            return Ok(INVALID_POINTER);
        }
        let sink = self.host.open(RATE, 2)?;
        let depth = or_default(u32_at(&param, 0xc), DEFAULT_DEPTH);
        state.next_context = handle + 1;
        state.contexts.push(Context {
            handle,
            frames,
            max_ports: or_default(u32_at(&param, 0), DEFAULT_PORTS),
            max_objects: u32_at(&param, 4),
            queue: Queue::new(depth, frames, RATE),
            sink: Arc::new(Mutex::new(sink)),
            attributes: Vec::new(),
        });
        Ok(0)
    }

    pub(super) fn context_destroy(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let handle = arg(args, 0);
        let mut state = self.lock("sceAudioOut2ContextDestroy")?;
        let Some(index) = state.contexts.iter().position(|c| c.handle == handle) else {
            return Ok(INVALID_PARAM);
        };
        state.contexts.remove(index);
        state.ports.retain(|port| port.context != handle);
        Ok(0)
    }

    pub(super) fn context_attributes(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (handle, list, count) = (arg(args, 0), arg(args, 1), arg(args, 2) as u32);
        let mut state = self.lock("sceAudioOut2ContextSetAttributes")?;
        let Some(context) = state.context(handle) else {
            return Ok(INVALID_PARAM);
        };
        if list == 0 {
            return Ok(INVALID_PARAM);
        }
        let mut entries = Vec::new();
        for index in 0..u64::from(count) {
            let Some(entry) = read(args, list + index * ENTRY_BYTES, ENTRY_BYTES as usize) else {
                return Ok(MEMORY_FAULT);
            };
            entries.push((u32_at(&entry, 0), u64_at(&entry, 0x10)));
        }
        for (id, size) in entries {
            context.attributes.retain(|(kept, _)| *kept != id);
            context.attributes.push((id, size));
        }
        Ok(0)
    }

    pub(super) fn advance(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let handle = arg(args, 0);
        let mut state = self.lock("sceAudioOut2ContextAdvance")?;
        if state.context(handle).is_none() {
            return Ok(INVALID_PARAM);
        }
        for port in state.ports.iter_mut().filter(|port| port.context == handle) {
            port.locked = false;
        }
        Ok(0)
    }

    pub(super) fn push(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAudioOut2ContextPush";
        let (handle, blocking) = (arg(args, 0), arg(args, 1) as u32 != 0);
        loop {
            let mut state = self.lock(NAME)?;
            let now = self.now();
            let Some(context) = state.context(handle) else {
                return Ok(INVALID_PARAM);
            };
            match context.queue.push(now, blocking) {
                Ok(()) => {
                    let Some((sink, pcm)) = state.grain(handle) else {
                        return Ok(INVALID_PARAM);
                    };
                    drop(state);
                    let mut sink = sink
                        .lock()
                        .map_err(|_| RegistryError::new(NAME, "stream", "lock poisoned"))?;
                    sink.write_cancellable(&pcm, &|| self.lifecycle.check_running(NAME))?;
                    return Ok(0);
                }
                Err(_) if !blocking => return Ok(NOT_READY),
                Err(wait) => {
                    drop(state);
                    self.lifecycle.sleep(wait, NAME)?;
                }
            }
        }
    }
}
