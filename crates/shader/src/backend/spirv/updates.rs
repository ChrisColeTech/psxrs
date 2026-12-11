//! Atomic updates of device memory: an image's texel (`image_atomics.rs`) or a buffer's dword.
//! Each runs only where its condition holds; what it found, when the program reads it, is 0
//! elsewhere.

mod update_loop;

use rspirv::spirv::{Scope, SelectionControl, Word};

use super::{Emitter, backend_error};
use crate::constants::BYTE_TO_DWORD_SHIFT;
use crate::model::{DwordUpdate, Error, TexelAtomic, ValueId};

impl Emitter<'_> {
    /// `op` on the word at `pointer`, at device scope and relaxed: the console orders a
    /// dispatch's atomics in no fixed way. Answers the word it found. Those with no device
    /// instruction run as a compare-exchange loop (`update_loop.rs`).
    pub(super) fn device_atomic(
        &mut self,
        op: TexelAtomic,
        pointer: Word,
        value: Word,
    ) -> Result<Word, Error> {
        let compare = op.compare().map(|compare| self.id(compare)).transpose()?;
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, Scope::Device as u32);
        let relaxed = self.builder.constant_bit32(word, 0);
        let (at, b) = (pointer, &mut self.builder);
        let found = match op {
            TexelAtomic::Add => b.atomic_i_add(word, None, at, scope, relaxed, value),
            TexelAtomic::Subtract => b.atomic_i_sub(word, None, at, scope, relaxed, value),
            TexelAtomic::SignedMin => b.atomic_s_min(word, None, at, scope, relaxed, value),
            TexelAtomic::UnsignedMin => b.atomic_u_min(word, None, at, scope, relaxed, value),
            TexelAtomic::SignedMax => b.atomic_s_max(word, None, at, scope, relaxed, value),
            TexelAtomic::UnsignedMax => b.atomic_u_max(word, None, at, scope, relaxed, value),
            TexelAtomic::And => b.atomic_and(word, None, at, scope, relaxed, value),
            TexelAtomic::Or => b.atomic_or(word, None, at, scope, relaxed, value),
            TexelAtomic::Xor => b.atomic_xor(word, None, at, scope, relaxed, value),
            TexelAtomic::Swap => b.atomic_exchange(word, None, at, scope, relaxed, value),
            TexelAtomic::CompareSwap { .. } => {
                let compare = compare.unwrap_or(value);
                b.atomic_compare_exchange(word, None, at, scope, relaxed, relaxed, value, compare)
            }
            TexelAtomic::Increment
            | TexelAtomic::Decrement
            | TexelAtomic::FloatMin
            | TexelAtomic::FloatMax => return self.exchange_loop(op, pointer, value),
        };
        found.map_err(backend_error)
    }

    /// Runs `update` in a block entered only where `condition` holds. `result` gets what the
    /// update found there and 0 elsewhere.
    pub(super) fn guarded_update(
        &mut self,
        condition: Word,
        result: Option<ValueId>,
        update: impl FnOnce(&mut Self) -> Result<Word, Error>,
    ) -> Result<(), Error> {
        let zero = self.builder.constant_bit32(self.types.word, 0);
        let before = self.current_label()?;
        let (then, merge) = (self.builder.id(), self.builder.id());
        self.builder
            .selection_merge(merge, SelectionControl::NONE)
            .map_err(backend_error)?;
        (self.builder.branch_conditional(condition, then, merge, [])).map_err(backend_error)?;
        self.builder
            .begin_block(Some(then))
            .map_err(backend_error)?;
        // Float views made in the block are not known after it (`guarded.rs`).
        let outside = self.floats.clone();
        let found = update(self)?;
        self.floats = outside;
        // The update may have made blocks of its own (`update_loop.rs`).
        let last = self.current_label()?;
        self.builder.branch(merge).map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        if let Some(result) = result {
            let pairs = [(found, last), (zero, before)];
            let phi = (self.builder.phi(self.types.word, None, pairs)).map_err(backend_error)?;
            self.ids[result.0 as usize] = Some(phi);
        }
        Ok(())
    }

    /// A buffer dword's update, where its guard (the lane and the V#'s range) holds.
    pub(super) fn update_dword(
        &mut self,
        (resource, byte_offset, value): (ValueId, ValueId, ValueId),
        guard: Option<ValueId>,
        update: DwordUpdate,
    ) -> Result<(), Error> {
        let word = self.types.word;
        let (_, element_pointer) = self.buffer_types();
        let (buffer, byte_offset, value) =
            (self.id(resource)?, self.id(byte_offset)?, self.id(value)?);
        let condition = match guard {
            Some(guard) => self.id(guard)?,
            None => {
                let boolean = self.boolean();
                self.builder.constant_true(boolean)
            }
        };
        let shift = self.builder.constant_bit32(word, BYTE_TO_DWORD_SHIFT);
        let zero = self.builder.constant_bit32(word, 0);
        let index = (self
            .builder
            .shift_right_logical(word, None, byte_offset, shift))
        .map_err(backend_error)?;
        // An update past the buffer is dropped and returns 0, as a load there reads (D4).
        let (index, inside) = self.bounded(buffer, index)?;
        let boolean = self.boolean();
        let condition = (self.builder)
            .logical_and(boolean, None, condition, inside)
            .map_err(backend_error)?;
        self.guarded_update(condition, update.result, |emitter| {
            let pointer = (emitter.builder)
                .access_chain(element_pointer, None, buffer, [zero, index])
                .map_err(backend_error)?;
            emitter.device_atomic(update.op, pointer, value)
        })
    }
}
