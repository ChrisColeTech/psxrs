//! `s_buffer_load` dwords in a gfx10 dispatch, checked against their V#'s range by the module:
//! out of range, the console reads 0 (rps5e `interp/mod.rs` `ScalarBufferLoad`: `offset + 4`
//! at most the records, times the stride when it has one), and so does the module, from dword
//! 0 of the binding. GTA VI's programs load from bindless tables at offsets made from
//! `v_readfirstlane_b32` of loaded values, which the dispatch's check can't place
//! (`thread_address.rs`); with the range checked here, it needs no place for such a load
//! through a binding the dispatch never stores to (`dispatch_own_dwords::checks_itself`).
//! The binding is the V#'s memory (`DispatchModule::buffer_memory`), which holds every dword
//! in range.

use crate::constants::{BYTE_TO_DWORD_SHIFT, COMPARE_NOT_EQUAL as NOT_EQUAL};
use crate::model::{
    BinaryOp as Op, Domain, Error, Generation, Instruction, Operand, ShaderStage, ValueId,
    ValueKind,
};
use crate::translate::Translator;
use crate::translate::built::Descriptor;

impl Translator<'_> {
    /// An `s_buffer_load`'s first dword: an immediate offset counts dwords, a register offset
    /// bytes.
    pub(in crate::translate) fn scalar_first(
        &mut self,
        instruction: &Instruction,
    ) -> Result<ValueId, Error> {
        match instruction.sources[1] {
            Operand::Constant(dword) => self.constant(dword),
            _ => {
                let bytes = self.register_bytes(instruction)?;
                self.with(Op::ShiftRightLogical, bytes, BYTE_TO_DWORD_SHIFT)
            }
        }
    }

    /// An `s_buffer_load`'s limit in bytes, as 64 bits: the low word and whether the high one
    /// isn't 0. The records, times the stride when there is one.
    pub(super) fn scalar_limit(
        &mut self,
        high: ValueId,
        records: ValueId,
    ) -> Result<(ValueId, ValueId), Error> {
        let stride = self.stride_of(high)?;
        let zero = self.constant(0)?;
        let strided = self.compare_values(Domain::Unsigned, NOT_EQUAL, stride, zero)?;
        let product = self.binary(Op::Multiply, records, stride)?;
        let limit = self.select(strided, product, records)?;
        let above = self.binary(Op::MultiplyHighUnsigned, records, stride)?;
        let above = self.select(strided, above, zero)?;
        let wide = self.compare_values(Domain::Unsigned, NOT_EQUAL, above, zero)?;
        Ok((limit, wide))
    }

    /// Whether dword `dword` of an `s_buffer_load` is in range.
    pub(super) fn scalar_inside(
        &mut self,
        (limit, wide): (ValueId, ValueId),
        dword: ValueId,
    ) -> Result<ValueId, Error> {
        let offset = self.with(Op::ShiftLeft, dword, BYTE_TO_DWORD_SHIFT)?;
        let fits = self.fits(offset, limit)?;
        self.or(wide, fits)
    }

    /// Dword `dword` of `buffer`, whose V# is `descriptor`: checked here in a gfx10 dispatch.
    pub(in crate::translate) fn scalar_word(
        &mut self,
        (buffer, descriptor): (ValueId, &Descriptor),
        dword: ValueId,
    ) -> Result<ValueId, Error> {
        let dispatch = self.binary.stage == ShaderStage::Compute;
        if !dispatch || self.binary.generation != Generation::Gfx10 {
            return self.word(ValueKind::BufferWord { buffer, dword });
        }
        let (high, records) = match descriptor {
            Descriptor::Words(first) => {
                let word = |index: u32| {
                    let path = first.offset(index);
                    path.ok_or_else(|| Error::InvalidIr(format!("no word {index} after {first}")))
                };
                let (high, records) = (word(1)?, word(2)?);
                (self.draw_value(high)?, self.draw_value(records)?)
            }
            Descriptor::Built(words) => (words[1], words[2]),
        };
        let limit = self.scalar_limit(high, records)?;
        let inside = self.scalar_inside(limit, dword)?;
        let zero = self.constant(0)?;
        let read = self.select(inside, dword, zero)?;
        self.program.bounded.push((read, dword));
        let word = self.word(ValueKind::BufferWord {
            buffer,
            dword: read,
        })?;
        self.select(inside, word, zero)
    }
}
