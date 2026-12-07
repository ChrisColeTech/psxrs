//! The shared-memory updates and the group barrier (`shared.rs` has the array).

use rspirv::spirv::{MemorySemantics, Scope, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, SharedOp};

impl Emitter<'_> {
    /// The update itself, relaxed and atomic in the group; a store is a plain store.
    pub(super) fn update(
        &mut self,
        op: SharedOp,
        pointer: Word,
        (value, compare): (Word, Option<Word>),
    ) -> Result<Option<Word>, Error> {
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, Scope::Workgroup as u32);
        let order = self
            .builder
            .constant_bit32(word, MemorySemantics::NONE.bits());
        let builder = &mut self.builder;
        let found = match op {
            SharedOp::Store => {
                builder
                    .store(pointer, value, None, [])
                    .map_err(backend_error)?;
                return Ok(None);
            }
            SharedOp::Add => builder.atomic_i_add(word, None, pointer, scope, order, value),
            SharedOp::Subtract => builder.atomic_i_sub(word, None, pointer, scope, order, value),
            SharedOp::SignedMinimum => {
                builder.atomic_s_min(word, None, pointer, scope, order, value)
            }
            SharedOp::SignedMaximum => {
                builder.atomic_s_max(word, None, pointer, scope, order, value)
            }
            SharedOp::UnsignedMinimum => {
                builder.atomic_u_min(word, None, pointer, scope, order, value)
            }
            SharedOp::UnsignedMaximum => {
                builder.atomic_u_max(word, None, pointer, scope, order, value)
            }
            SharedOp::And => builder.atomic_and(word, None, pointer, scope, order, value),
            SharedOp::Or => builder.atomic_or(word, None, pointer, scope, order, value),
            SharedOp::Xor => builder.atomic_xor(word, None, pointer, scope, order, value),
            SharedOp::Exchange => builder.atomic_exchange(word, None, pointer, scope, order, value),
            SharedOp::CompareSwap => {
                let compare = compare.ok_or_else(|| {
                    Error::Spirv("a compare-and-swap of shared memory has no comparand".into())
                })?;
                let (equal, unequal) = (order, order);
                builder.atomic_compare_exchange(
                    word, None, pointer, scope, equal, unequal, value, compare,
                )
            }
        };
        found.map(Some).map_err(backend_error)
    }

    /// A group barrier: every thread waits for the group, and what each wrote to shared
    /// memory, buffers and images before it is seen after it.
    pub(super) fn group_barrier(&mut self) -> Result<(), Error> {
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, Scope::Workgroup as u32);
        let seen = MemorySemantics::ACQUIRE_RELEASE
            | MemorySemantics::WORKGROUP_MEMORY
            | MemorySemantics::UNIFORM_MEMORY
            | MemorySemantics::IMAGE_MEMORY;
        let seen = self.builder.constant_bit32(word, seen.bits());
        self.builder
            .control_barrier(scope, scope, seen)
            .map_err(backend_error)
    }
}
