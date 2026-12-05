//! A checked dispatch on the device: each binding's guest memory is copied in, the dispatch
//! runs and is waited for, and the dwords it changed in a binding it stores to are written
//! back to guest memory. A dword the dispatch left as it was isn't written, so nothing it
//! didn't store to changes. Memory inside a render target is refused (`Checked`).

use os::GuestAccess;
use shader::{BoundMemory, DispatchInputs};

use super::program::refused;
use crate::constants::gfx10_dispatch::BINDING_LIMIT;
use crate::model::Error;
use crate::services::platform::{Binding, Compute, Kind};

/// Reads a binding's memory.
fn read(memory: &dyn GuestAccess, bound: &BoundMemory) -> Result<Vec<u8>, Error> {
    let range = bound.range;
    if range.bytes == 0 {
        return Err(refused("binds no memory to a buffer it uses"));
    }
    if range.bytes > BINDING_LIMIT {
        let reason = format!("binds {} of guest memory, past the limit", range);
        return Err(refused(&reason));
    }
    let mut bytes = vec![0; range.bytes as usize];
    memory.read(range.address, &mut bytes)?;
    Ok(bytes)
}

/// Writes the dwords of `after` that differ from `before`, in runs.
fn write_changed(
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
        memory.write(address + 4 * first as u64, bytes)?;
        written += index - first;
    }
    Ok(written)
}

/// Runs the checked inputs. `stored` are the bindings the module stores to. Answers how many
/// dwords it changed.
pub(super) fn run(
    compute: &mut Compute,
    memory: &dyn GuestAccess,
    inputs: &DispatchInputs<'_>,
    stored: &[u32],
) -> Result<usize, Error> {
    let mut memories = Vec::new();
    let mut bindings = Vec::new();
    for bound in &inputs.memory {
        bindings.push(Binding {
            binding: bound.binding,
            kind: Kind::Storage,
            memory: memories.len(),
            offset: 0,
            bytes: bound.range.bytes,
        });
        memories.push(read(memory, bound)?);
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
    let after = compute.run(inputs.spirv, &bindings, &memories, inputs.groups)?;
    let mut changed = 0;
    for (index, bound) in inputs.memory.iter().enumerate() {
        if stored.contains(&bound.binding) {
            let address = bound.range.address;
            changed += write_changed(memory, address, &memories[index], &after[index])?;
        }
    }
    Ok(changed)
}
