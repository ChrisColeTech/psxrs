//! What a wave-model dispatch may write in guest memory, found before it runs
//! (docs/waves/W3.md §3), so the host waits for it only when it reads there. The wave model
//! writes guest memory through `buffer_store`, `tbuffer_store` and `buffer_atomic` only, at
//! the V#'s base plus `soffset`, and never at a dword past the buffer's size (`stride *
//! num_records`, or `num_records` bytes when the stride is 0; `shader/wave/emit/buffer.rs`);
//! `flat_*` stores and atomics write anywhere. So the writes lie within every buffer V# the
//! program names (`shader::dispatch_reads`), each from its base to its size past the largest
//! constant `soffset`. A program with a `flat_*` write, a store whose `soffset` is a register,
//! or a V# no path names may write any memory (`None`). Its images are not memory here: a
//! dispatch with images runs alone and is waited for (`compute_wave_images.rs`).

use std::collections::HashMap;

use os::GuestAccess;
use shader::{Class, DescriptorKind, Generation, Operand, ShaderBinary, WordPath};

use super::compute_state::{DispatchState, Key};
use super::compute_wave_later::held;
use super::stages::words_at;
use crate::model::Error;
use crate::services::executor::QueuedWrite;

/// The mnemonics' beginnings of the wave model's writes of guest memory by V#, and by address.
const BUFFER_WRITES: [&str; 3] = ["buffer_store", "tbuffer_store", "buffer_atomic"];
const FLAT_WRITES: [&str; 2] = ["flat_store", "flat_atomic"];

/// A program's writes, by what it names: its buffer V#s and the largest constant `soffset`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Plan {
    buffers: Vec<WordPath>,
    reach: u64,
}

/// Each program's plan, worked out once; `None` when it may write any memory.
#[derive(Default)]
pub(super) struct WritePlans(HashMap<Key, Option<Plan>>);

/// The plan of `binary` with `COMPUTE_PGM_RSRC2` = `resources`.
pub(super) fn plan(binary: &ShaderBinary, resources: u32) -> Option<Plan> {
    let instructions = shader::disassemble(Generation::Gfx7, &binary.code).ok()?;
    let (mut stores, mut reach) = (false, 0u64);
    for instruction in &instructions {
        let name = instruction.mnemonic();
        if FLAT_WRITES.iter().any(|it| name.starts_with(it)) {
            return None;
        }
        if !BUFFER_WRITES.iter().any(|it| name.starts_with(it)) {
            continue;
        }
        if !matches!(instruction.class, Class::Mubuf | Class::Mtbuf) {
            return None;
        }
        match instruction.sources[2] {
            Operand::Constant(offset) => reach = reach.max(u64::from(offset)),
            _ => return None,
        }
        stores = true;
    }
    if !stores {
        return Some(Plan {
            buffers: Vec::new(),
            reach: 0,
        });
    }
    let reads = shader::dispatch_reads(binary, resources).ok()?;
    let buffers = reads
        .into_iter()
        .filter(|read| read.kind == DescriptorKind::Buffer);
    let buffers = buffers.map(|read| read.path).collect::<Option<Vec<_>>>()?;
    Some(Plan { buffers, reach })
}

/// The guest range a buffer V#'s four words cover, from its base to its size past `reach`.
pub(super) fn covered(words: [u32; 4], reach: u64) -> (u64, u64) {
    // The wave model's address is 40 bits, as the console's (`BASE_HIGH_MASK`): the V#'s
    // other high bits are not part of it.
    let high = words[1] & shader::wave_layout::BASE_HIGH_MASK;
    let base = u64::from(words[0]) | u64::from(high) << 32;
    let stride = u64::from(words[1] >> 16 & 0x3fff);
    let records = u64::from(words[2]);
    let size = match stride {
        0 => records,
        stride => stride * records,
    };
    (base, reach + size)
}

impl WritePlans {
    /// What this dispatch of the program at `key` may write: ranges, or `None` for any.
    pub(super) fn writes(
        &mut self,
        key: &Key,
        binary: &ShaderBinary,
        memory: &dyn GuestAccess,
    ) -> Result<Option<Vec<(u64, u64)>>, Error> {
        let plan = self.0.entry(*key).or_insert_with(|| plan(binary, key.2));
        let Some(plan) = plan.as_ref() else {
            return Ok(None);
        };
        let user = &binary.registers.user_sgprs;
        let mut ranges = Vec::with_capacity(plan.buffers.len());
        for path in &plan.buffers {
            let words = words_at(path, user, memory, 4)?;
            let words = words.get(..4).and_then(|it| it.try_into().ok());
            let words: [u32; 4] = words.unwrap_or_default();
            ranges.push(covered(words, plan.reach));
        }
        Ok(Some(ranges))
    }
}

impl DispatchState {
    /// Runs the wave-model dispatches put off (`platform/wave_stream.rs`) to their end.
    pub(super) fn settle(&mut self) -> Result<(), Error> {
        let Some(runner) = &self.runner else {
            return Ok(());
        };
        held(runner)?.settle().map(drop)
    }

    /// Sends the wave-model dispatches put off, waiting for nothing: the host's own reads of
    /// what they may write wait for them (`platform/wave_flight.rs`).
    pub(super) fn send(&mut self) -> Result<(), Error> {
        let Some(runner) = &self.runner else {
            return Ok(());
        };
        held(runner)?.send()
    }

    /// A packet's write after the dispatches put off, made in order by the device: false when
    /// none is put off (`platform/wave_queued.rs`).
    pub(super) fn after(&mut self, write: QueuedWrite) -> Result<bool, Error> {
        if self.runner.is_none() {
            return Ok(false);
        }
        // A GDS transfer needs no dispatch before it: the GDS is the device's own.
        let gds = match write {
            QueuedWrite::Gds(_) => Some(self.gds_buffer()?),
            _ => None,
        };
        let Some(runner) = &self.runner else {
            return Ok(false);
        };
        let mut runner = held(runner)?;
        match write {
            QueuedWrite::Gds(write) => match gds {
                Some(gds) => runner.gds(gds, write),
                None => Ok(false),
            },
            QueuedWrite::Word { address, value } => runner.label(address, value),
            QueuedWrite::Copy {
                source,
                target,
                bytes,
            } => runner.copy(source, target, bytes),
        }
    }

    /// What the writes queued after the dispatches leave at `address` (`WaveRunner`).
    pub(super) fn queued_word(&self, address: u64) -> Option<Option<u32>> {
        held(self.runner.as_ref()?).ok()?.queued_word(address)
    }
}

#[cfg(test)]
#[path = "tests/compute_wave_writes.rs"]
mod tests;
