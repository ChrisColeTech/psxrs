//! Dword loads through a V# the program loads while it runs: GTA VI's GPU-driven compute
//! programs load a V# from a bindless table at an index that is the lane's own
//! (`v_readfirstlane_b32` in a scalarising loop), then `s_buffer_load` and `buffer_load_dword*`
//! through it. No binding can name that memory before the dispatch runs, so each dword is a
//! `GuestBufferWord`: read through the guest map (`guest.rs`), as a pointer in VGPRs is, under
//! the V#'s range check, which the module works out from the words at run time.
//!
//! Reference-matched (rps5e `interp/buffer.rs` `buffer_in_bounds`, `buffer_byte_address`;
//! `interp/mod.rs` `ScalarBufferLoad`):
//! - `s_buffer_load`: the dword at `(base & !3) + offset`, the offset rounded down to dwords;
//!   in range when `offset + 4` is at most the records, times the stride when it has one.
//! - `buffer_load_dword*`: each dword `k` at `base + ((index * stride + offset + soffset +
//!   4 k) & !3)`, offsets wrapping at 32 bits, `offset` the VGPR's and the instruction's. In
//!   range by `OOB_SELECT` (`RangeCheck`), with `offset + 4 k` and 4 bytes. A swizzled V#
//!   with a stride, the lane added to the index, another type than a buffer's and a base
//!   that isn't a multiple of four have no rule here: such a lane reads nothing and stops the
//!   run (`guest_map::UNRULED`).
//!
//! Only a dispatch reports what it read; stores, atomics and formatted loads through such a
//! V# keep their refusals.

use crate::constants::gfx10::ADDRESS_HIGH_MASK;
use crate::constants::{
    BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, BYTE_TO_DWORD_SHIFT, COMPARE_LESS, DWORD_BYTES,
};
use crate::model::{
    BinaryOp as Op, Domain, Error, Generation, Instruction, Operand, ShaderStage, ValueId,
    ValueKind,
};
use crate::translate::Translator;

pub(super) const AT_MOST: u8 = COMPARE_LESS | super::super::COMPARE_EQUAL;
pub(super) const DWORD: u32 = DWORD_BYTES as u32;

impl Translator<'_> {
    /// The words of the V# in the four SGPRs from `operand`, in a gfx10 dispatch; otherwise
    /// `refused`, the reason no binding reads it.
    pub(super) fn loaded_words(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        refused: Error,
    ) -> Result<[ValueId; 4], Error> {
        let dispatch = self.binary.stage == ShaderStage::Compute;
        if !dispatch || self.binary.generation != Generation::Gfx10 {
            return Err(refused);
        }
        self.built_values(instruction, operand)?.ok_or(refused)
    }

    /// `high:low + bytes`, unsigned.
    pub(super) fn plus(
        &mut self,
        (low, high): (ValueId, ValueId),
        bytes: ValueId,
    ) -> Result<[ValueId; 2], Error> {
        let sum = self.binary(Op::Add, low, bytes)?;
        let carried = self.compare_values(Domain::Unsigned, COMPARE_LESS, sum, low)?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let carry = self.select(carried, one, zero)?;
        Ok([sum, self.binary(Op::Add, high, carry)?])
    }

    /// The stride field of V# word 1.
    pub(super) fn stride_of(&mut self, high: ValueId) -> Result<ValueId, Error> {
        let stride = self.with(Op::ShiftRightLogical, high, BUFFER_STRIDE_SHIFT)?;
        self.with(Op::And, stride, BUFFER_STRIDE_MASK)
    }

    /// Whether 4 bytes at `offset` fit in `size`: `size >= 4`, `offset <= size - 4`.
    pub(super) fn fits(&mut self, offset: ValueId, size: ValueId) -> Result<ValueId, Error> {
        self.fits_bytes(offset, size, DWORD)
    }

    /// Whether `bytes` bytes at `offset` fit in `size`.
    pub(super) fn fits_bytes(
        &mut self,
        offset: ValueId,
        size: ValueId,
        bytes: u32,
    ) -> Result<ValueId, Error> {
        let count = self.constant(bytes)?;
        self.fits_count(offset, size, count)
    }

    /// Whether `count` bytes (a value) at `offset` fit in `size`.
    pub(super) fn fits_count(
        &mut self,
        offset: ValueId,
        size: ValueId,
        count: ValueId,
    ) -> Result<ValueId, Error> {
        let room = self.compare_values(Domain::Unsigned, AT_MOST, count, size)?;
        let last = self.binary(Op::Subtract, size, count)?;
        let before = self.compare_values(Domain::Unsigned, AT_MOST, offset, last)?;
        self.and(room, before)
    }

    /// One guarded dword per address, then the registers, which may be the address's.
    pub(super) fn guest_dwords(
        &mut self,
        instruction: &Instruction,
        dwords: Vec<([ValueId; 2], ValueId)>,
        unruled: ValueId,
        registers: &[Operand],
    ) -> Result<(), Error> {
        let loaded = self.guest_reads(dwords, unruled)?;
        for (register, value) in registers.iter().zip(loaded) {
            self.write(instruction, *register, value)?;
        }
        Ok(())
    }

    /// One guarded dword per address: 0 where it isn't `inside`, the lane is off, or the
    /// shape is `unruled`.
    pub(super) fn guest_reads(
        &mut self,
        dwords: Vec<([ValueId; 2], ValueId)>,
        unruled: ValueId,
    ) -> Result<Vec<ValueId>, Error> {
        let unruled = self.and(unruled, self.active)?;
        let ruled = self.not(unruled)?;
        let mut loaded = Vec::new();
        for (address, inside) in dwords {
            let inside = self.and(inside, ruled)?;
            let inside = self.and(inside, self.active)?;
            let kind = ValueKind::GuestBufferWord {
                address,
                inside,
                unruled,
            };
            loaded.push(self.word(kind)?);
        }
        Ok(loaded)
    }

    /// `s_buffer_load_dword*` through a V# loaded at run time.
    pub(in crate::translate) fn loaded_scalar(
        &mut self,
        instruction: &Instruction,
        count: u8,
        refused: Error,
    ) -> Result<(), Error> {
        let [low, high, records, _] =
            self.loaded_words(instruction, instruction.sources[0], refused)?;
        let Some(registers) = self.loaded(instruction.destination, count) else {
            return Err(self.untranslated(instruction));
        };
        let first = self.scalar_first(instruction)?;
        let limit = self.scalar_limit(high, records)?;
        let base = self.with(Op::And, low, !(DWORD - 1))?;
        let base = (base, self.with(Op::And, high, ADDRESS_HIGH_MASK)?);
        let mut dwords = Vec::new();
        for index in 0..u32::from(count) {
            let dword = self.with(Op::Add, first, index)?;
            let inside = self.scalar_inside(limit, dword)?;
            let offset = self.with(Op::ShiftLeft, dword, BYTE_TO_DWORD_SHIFT)?;
            dwords.push((self.plus(base, offset)?, inside));
        }
        let unruled = self.flag(false)?;
        self.guest_dwords(instruction, dwords, unruled, &registers)
    }
}
