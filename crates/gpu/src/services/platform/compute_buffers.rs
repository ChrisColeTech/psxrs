//! One checked dispatch's buffers on the device: each binding's guest memory is copied in, the
//! dispatch runs and is waited for, and the dwords it changed in a binding it stores to are
//! written back to guest memory. A dword the dispatch left as it was isn't written, so nothing
//! it didn't store to changes. Memory inside a render target is refused (`Checked`).
//!
//! A gfx7 dispatch (`renderer/compute.rs`) and a gfx10 one (`services/gfx10/dispatch`) both run
//! through here; each names its program in a refusal through `refused`.

use os::GuestAccess;
use shader::{BoundMemory, DispatchInputs, FetchedBuffer};

use super::{Binding, Kind};
use crate::constants::gfx10_dispatch::BINDING_LIMIT;
use crate::model::Error;

/// Writes the dwords of `after` that differ from `before`, in runs.
pub(super) fn write_changed(
    memory: &dyn GuestAccess,
    address: u64,
    before: &[u8],
    after: &[u8],
) -> Result<usize, Error> {
    let (before, after) = (before.as_chunks::<4>().0, after.as_chunks::<4>().0);
    let mut written = 0;
    let mut index = 0;
    while index < after.len() {
        if before[index] == after[index] {
            index += 1;
            continue;
        }
        let first = index;
        while index < after.len() && before[index] != after[index] {
            index += 1;
        }
        let bytes = after[first..index].as_flattened();
        let at = address + 4 * first as u64;
        crate::services::write_watch::note("a dispatch buffer", at, bytes.len());
        memory.write(at, bytes)?;
        written += index - first;
    }
    Ok(written)
}

/// Runs the checked inputs with `execute`, which is given the buffers and their memories and
/// answers the memories after. `stored` are the bindings the module stores to. `kept` are
/// bindings of buffers the caller keeps between runs (the GDS, `Compute::gds_buffer`): bound as
/// they are, not copied. An image's memory isn't copied: the device has its texels
/// (`dispatch_images.rs`). Answers how many dwords it changed.
pub(crate) fn run(
    execute: impl FnOnce(&[Binding], &[Vec<u8>]) -> Result<Vec<Vec<u8>>, Error>,
    memory: &dyn GuestAccess,
    inputs: &DispatchInputs<'_>,
    stored: &[u32],
    kept: &[Binding],
    refused: impl Fn(String) -> Error,
) -> Result<usize, Error> {
    let mut memories = Vec::new();
    let mut bindings = Vec::new();
    // A formatted load's binding is a copy of the bytes it can reach, at least a dword: one
    // out of range reads dword 0 (`shader::DispatchInputs::fetched`). Never stored to.
    let loaded = |binding: u32| inputs.fetched.iter().any(|it| it.0 == binding);
    let buffer = |bound: &&BoundMemory| {
        inputs.buffers.iter().any(|it| it.0 == bound.binding) || loaded(bound.binding)
    };
    let buffers: Vec<&BoundMemory> = inputs.memory.iter().filter(buffer).collect();
    for bound in &buffers {
        let range = bound.range;
        let mut bytes = match range.bytes {
            // A V# with no records (a null buffer) names no memory: bound empty, and the
            // device's robust access drops any access past it, as the console drops one past a
            // 0-record V#.
            0 => Vec::new(),
            _ if range.bytes > BINDING_LIMIT => {
                return Err(refused(format!(
                    "binds {} of guest memory, past the limit",
                    range
                )));
            }
            _ => {
                let mut bytes = vec![0; range.bytes as usize];
                memory.read(range.address, &mut bytes)?;
                bytes
            }
        };
        if loaded(bound.binding) {
            let reach =
                u32::try_from(bytes.len()).map_err(|_| refused("loads too much".to_owned()))?;
            bytes.resize(FetchedBuffer::binding_bytes(0, reach) as usize, 0);
        }
        bindings.push(Binding {
            binding: bound.binding,
            kind: Kind::Storage,
            memory: memories.len(),
            offset: 0,
            bytes: bytes.len() as u64,
        });
        memories.push(bytes);
    }
    if let Some(binding) = inputs.resources.words_binding {
        let words: Vec<u8> = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
        bindings.push(Binding {
            binding,
            kind: Kind::Uniform,
            memory: memories.len(),
            offset: 0,
            bytes: words.len() as u64,
        });
        memories.push(words);
    }
    bindings.extend_from_slice(kept);
    let after = execute(&bindings, &memories)?;
    let mut changed = 0;
    for (index, bound) in buffers.iter().enumerate() {
        if stored.contains(&bound.binding) {
            let address = bound.range.address;
            changed += write_changed(memory, address, &memories[index], &after[index])?;
        }
    }
    Ok(changed)
}
