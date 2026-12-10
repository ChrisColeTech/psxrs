//! A lane-path dispatch's buffers (docs/waves/W1c.md §1, docs/16 §6.1 "bind, don't walk"):
//! each V#'s range is bound in place, as an offset into the imported piece of guest memory
//! that holds it (the wave model's pieces, `wave_memory.rs`, shared with the draws' imports),
//! so the dispatch reads and writes the live memory and nothing is copied. A range the device
//! can't bind there (an offset off its storage alignment, or a range across two pieces) is
//! copied in and its changed dwords written back, as a checked dispatch's are
//! (`compute_buffers.rs`). A formatted load's binding is always a copy, padded as the module
//! expects (`shader::FetchedBuffer::binding_bytes`), and the word block a uniform copy.

use std::sync::Arc;

use os::GuestAccess;
use os::sections::GuestSections;
use shader::{DispatchInputs, FetchedBuffer};

use super::compute_buffers::write_changed;
use super::context::Context;
use super::wave_memory::WaveMemory;
use super::{Binding, Kind};
use crate::constants::gfx10_dispatch::BINDING_LIMIT;
use crate::model::Error;

/// The guest memory a lane-path dispatch binds from.
pub(crate) struct LaneMemory {
    memory: WaveMemory,
    alignment: u64,
}

/// One dispatch's buffer bindings and the copies among them.
pub(crate) struct LaneBuffers {
    pub bindings: Vec<Binding>,
    pub memories: Vec<Vec<u8>>,
    /// The copies of stored ranges: memory index and guest address.
    back: Vec<(usize, u64)>,
    /// Bindings bound in place, and bindings copied.
    pub direct: u32,
    pub copied: u32,
}

impl LaneMemory {
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        let limits = &context.properties.limits;
        let alignment = limits.min_storage_buffer_offset_alignment.max(4);
        Ok(Self {
            memory: WaveMemory::create(context)?,
            alignment,
        })
    }

    /// The bindings of `inputs`' buffers, words and formatted loads. `stored` are the
    /// bindings the module stores to.
    pub fn buffers(
        &mut self,
        inputs: &DispatchInputs<'_>,
        stored: &[u32],
        (guest, sections): (&dyn GuestAccess, &dyn GuestSections),
    ) -> Result<LaneBuffers, Error> {
        self.memory.sync(sections)?;
        let mut found = LaneBuffers {
            bindings: Vec::new(),
            memories: Vec::new(),
            back: Vec::new(),
            direct: 0,
            copied: 0,
        };
        let fetched = |binding: u32| inputs.fetched.iter().any(|it| it.0 == binding);
        for bound in &inputs.memory {
            let (binding, range) = (bound.binding, bound.range);
            let piece = (range.bytes > 0 && !fetched(binding))
                .then(|| self.memory.locate(range.address, range.bytes))
                .flatten()
                .filter(|(_, offset)| offset.is_multiple_of(self.alignment));
            if let Some((buffer, offset)) = piece {
                found.direct += 1;
                found.bindings.push(Binding {
                    binding,
                    kind: Kind::Kept(buffer),
                    memory: 0,
                    offset,
                    bytes: range.bytes,
                });
                continue;
            }
            if range.bytes > BINDING_LIMIT {
                let text = format!("the lane path copies {range}, past the limit");
                return Err(Error::Unsupported(text));
            }
            // A V# of no records reads 0 everywhere: one zero dword, never written back.
            let mut bytes = vec![0; range.bytes as usize];
            if !bytes.is_empty() {
                guest.read(range.address, &mut bytes)?;
            }
            if fetched(binding) || bytes.is_empty() {
                let reach = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
                bytes.resize(FetchedBuffer::binding_bytes(0, reach) as usize, 0);
            } else if stored.contains(&binding) {
                found.back.push((found.memories.len(), range.address));
            }
            found.copied += 1;
            found.push_copy(binding, Kind::Storage, bytes);
        }
        if let Some(binding) = inputs.resources.words_binding {
            let words = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
            found.push_copy(binding, Kind::Uniform, words);
        }
        Ok(found)
    }
}

impl LaneBuffers {
    fn push_copy(&mut self, binding: u32, kind: Kind, bytes: Vec<u8>) {
        self.bindings.push(Binding {
            binding,
            kind,
            memory: self.memories.len(),
            offset: 0,
            bytes: bytes.len() as u64,
        });
        self.memories.push(bytes);
    }

    /// Writes the dwords a copied stored range changed back to guest memory; answers how many.
    pub fn write_back(&self, after: &[Vec<u8>], guest: &dyn GuestAccess) -> Result<usize, Error> {
        let mut changed = 0;
        for &(index, address) in &self.back {
            let (before, now) = (&self.memories[index], &after[index]);
            changed += write_changed(guest, address, before, now)?;
        }
        Ok(changed)
    }
}
