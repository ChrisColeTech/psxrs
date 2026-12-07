//! `buffer_load_dword*` through a V# loaded at run time (`buffer.rs` has the rules).

use super::buffer::DWORD;
use crate::constants::gfx10::{
    ADDRESS_HIGH_MASK, V_ADD_LANE, V_RANGE_SHIFT, V_SWIZZLE, V_TWO_BITS, V_TYPE_SHIFT,
};
use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL, FIELD_FLAGS};
use crate::model::{BinaryOp as Op, BufferControl, Domain, Error, Instruction, Operand, ValueId};
use crate::translate::Translator;

/// A compare's outcome mask: equal.
const EQUAL: u8 = 0b010;

/// One MUBUF or MTBUF access through a V# loaded at run time: the V#'s words and fields, and
/// the address's parts.
pub(super) struct Access {
    pub words: [ValueId; 4],
    pub index: ValueId,
    pub stride: ValueId,
    pub records: ValueId,
    pub soffset: ValueId,
    /// `OOB_SELECT`.
    pub select: ValueId,
    /// The VGPR's offset and the instruction's.
    pub offset: ValueId,
    /// `index * stride + offset + soffset`, which the base's 48 bits are added to.
    pub relative: ValueId,
    pub base: (ValueId, ValueId),
}

impl Translator<'_> {
    fn not_zero(&mut self, value: ValueId) -> Result<ValueId, Error> {
        let zero = self.constant(0)?;
        self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, value, zero)
    }

    /// Whether `bytes` bytes at `offset` (the VGPR's, the instruction's and the part's) are
    /// in range, by `OOB_SELECT`.
    pub(super) fn in_range_at(
        &mut self,
        access: &Access,
        offset: ValueId,
        bytes: u32,
    ) -> Result<ValueId, Error> {
        let count = self.constant(bytes)?;
        self.in_range_for(access, offset, count)
    }

    /// `in_range_at` for a count of bytes that is a value.
    pub(super) fn in_range_for(
        &mut self,
        access: &Access,
        offset: ValueId,
        bytes: ValueId,
    ) -> Result<ValueId, Error> {
        let unsigned = Domain::Unsigned;
        let indexed = self.compare_values(unsigned, COMPARE_LESS, access.index, access.records)?;
        let in_record = self.fits_count(offset, access.stride, bytes)?;
        let structured = self.and(indexed, in_record)?;
        let not_empty = self.not_zero(access.records)?;
        let at_most = super::buffer::AT_MOST;
        let starts = self.compare_values(unsigned, at_most, access.soffset, access.records)?;
        let raw = self.binary(Op::Subtract, access.records, access.soffset)?;
        let raw = self.fits_count(offset, raw, bytes)?;
        let raw = self.and(starts, raw)?;
        let mut inside = self.flag(false)?;
        for (number, check) in (0..).zip([structured, indexed, not_empty, raw]) {
            let selected = self.with(Op::Subtract, access.select, number)?;
            let zero = self.constant(0)?;
            let selected = self.compare_values(unsigned, EQUAL, selected, zero)?;
            let this = self.and(selected, check)?;
            inside = self.or(inside, this)?;
        }
        Ok(inside)
    }

    /// The shapes with no rule here: swizzled with a stride, the lane added to the index,
    /// another type than a buffer's, and, when `aligned`, a base that isn't a multiple of four.
    pub(super) fn unruled(&mut self, access: &Access, aligned: bool) -> Result<ValueId, Error> {
        let [low, high, _, control] = access.words;
        let strided = self.not_zero(access.stride)?;
        let swizzled = self.with(Op::And, high, V_SWIZZLE)?;
        let swizzled = self.not_zero(swizzled)?;
        let swizzled = self.and(swizzled, strided)?;
        let lane = self.with(Op::And, control, V_ADD_LANE)?;
        let lane = self.not_zero(lane)?;
        let kind = self.with(Op::ShiftRightLogical, control, V_TYPE_SHIFT)?;
        let kind = self.not_zero(kind)?;
        let either = self.or(swizzled, lane)?;
        let either = self.or(either, kind)?;
        if !aligned {
            return Ok(either);
        }
        let unaligned = self.with(Op::And, low, DWORD - 1)?;
        let unaligned = self.not_zero(unaligned)?;
        self.or(either, unaligned)
    }

    /// The access's parts, from its operands and the V# in `instruction.sources[1]`.
    pub(super) fn loaded_access(
        &mut self,
        instruction: &Instruction,
        control: BufferControl,
        refused: Error,
    ) -> Result<Access, Error> {
        let words = self.loaded_words(instruction, instruction.sources[1], refused)?;
        if control.address64 || control.texture_fail {
            let reason = "addr64 and tfe are not translated";
            return Err(self.error(instruction, FIELD_FLAGS, reason));
        }
        // A formatted load with no address register is record 0 (`lower/memory.rs`).
        let (mut register, listed) = match instruction.sources[0] {
            Operand::Vgpr(register) => (register, true),
            Operand::Constant(0) if !control.offset_enable => (0, false),
            _ => return Err(self.untranslated(instruction)),
        };
        let [low, high, records, control_word] = words;
        let zero = self.constant(0)?;
        let mut index = zero;
        if control.index_enable && listed {
            index = self.read(instruction, Operand::Vgpr(register))?;
            register = register.wrapping_add(1);
        }
        let mut offset = self.constant(u32::from(control.offset))?;
        if control.offset_enable {
            let vgpr = self.read(instruction, Operand::Vgpr(register))?;
            offset = self.binary(Op::Add, vgpr, offset)?;
        }
        let soffset = match instruction.sources[2] {
            Operand::Constant(0) => zero,
            other => self.read(instruction, other)?,
        };
        let stride = self.stride_of(high)?;
        let select = self.with(Op::ShiftRightLogical, control_word, V_RANGE_SHIFT)?;
        let select = self.with(Op::And, select, V_TWO_BITS)?;
        let record = self.binary(Op::Multiply, index, stride)?;
        let relative = self.binary(Op::Add, record, offset)?;
        let relative = self.binary(Op::Add, relative, soffset)?;
        let base = (low, self.with(Op::And, high, ADDRESS_HIGH_MASK)?);
        Ok(Access {
            words,
            index,
            stride,
            records,
            soffset,
            select,
            offset,
            relative,
            base,
        })
    }

    /// `buffer_load_dword*` of `count` dwords into `data` on.
    pub(in crate::translate) fn loaded_vector(
        &mut self,
        instruction: &Instruction,
        (control, data, count): (BufferControl, u8, u8),
        refused: Error,
    ) -> Result<(), Error> {
        let access = self.loaded_access(instruction, control, refused)?;
        let mut dwords = Vec::new();
        for number in 0..u32::from(count) {
            let at = self.with(Op::Add, access.offset, DWORD * number)?;
            let inside = self.in_range_at(&access, at, DWORD)?;
            let byte = self.with(Op::Add, access.relative, DWORD * number)?;
            let byte = self.with(Op::And, byte, !(DWORD - 1))?;
            dwords.push((self.plus(access.base, byte)?, inside));
        }
        let unruled = self.unruled(&access, true)?;
        let registers: Vec<_> = (0..count)
            .map(|step| Operand::Vgpr(data.wrapping_add(step)))
            .collect();
        self.guest_dwords(instruction, dwords, unruled, &registers)
    }
}
