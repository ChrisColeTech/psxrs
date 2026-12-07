//! Global loads whose whole address is a VGPR pair (`off`): a pointer each lane holds, which
//! GTA VI's GPU-driven compute programs load from a buffer per lane. No binding names the
//! memory, so each dword is a `GuestWord`, which the module reads through the guest map
//! (`constants::guest_map`) and the run checks afterwards (docs/waves/RDNA.md batch 12).
//!
//! The address is `v[n+1]:v[n]` plus the signed 12-bit offset, a 64-bit sum; dword `i` is read
//! at that plus `4 i`, from the dword it falls in (as the scalar-base rule takes an unaligned
//! address). Only a dispatch can report what it read, so a draw's is refused by name.

mod address_form;
mod bounded;
mod buffer;
mod buffer_format;
mod buffer_typed;
mod buffer_vector;
mod format_runtime;
mod inline_range;

use crate::constants::gfx10::FIELD_FLAT;
use crate::model::{
    BinaryOp as Op, Domain, Error, Instruction, Operand, ShaderStage, ValueId, ValueKind,
};
use crate::translate::Translator;

/// A compare's outcome mask: less.
const LESS: u8 = 0b001;
/// The bits of a byte address that aren't its dword's.
const DWORD_ADDRESS: u32 = !3;

impl Translator<'_> {
    /// `high:low` plus `step`, as 64 bits.
    fn add_wide(
        &mut self,
        (low, high): (ValueId, ValueId),
        step: i64,
    ) -> Result<(ValueId, ValueId), Error> {
        let (step_low, step_high) = (step as u32, (step >> u32::BITS) as u32);
        let sum = self.with(Op::Add, low, step_low)?;
        let carried = self.compare_values(Domain::Unsigned, LESS, sum, low)?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let carry = self.select(carried, one, zero)?;
        let high = self.with(Op::Add, high, step_high)?;
        let high = self.binary(Op::Add, high, carry)?;
        Ok((sum, high))
    }

    pub(super) fn guest_load(
        &mut self,
        instruction: &Instruction,
        (data, dwords): (u8, u8),
        offset: i32,
    ) -> Result<(), Error> {
        if self.binary.stage != ShaderStage::Compute {
            let reason = "a load through a pointer in VGPRs in a draw has no rule: only a \
                          dispatch reports what it read";
            return Err(self.error(instruction, FIELD_FLAT, reason));
        }
        let Operand::Vgpr(first) = instruction.sources[0] else {
            return Err(self.untranslated(instruction));
        };
        let low = self.read(instruction, Operand::Vgpr(first))?;
        let high = self.read(instruction, Operand::Vgpr(first.wrapping_add(1)))?;
        let mut loaded = Vec::new();
        for index in 0..i64::from(dwords) {
            let (low, high) = self.add_wide((low, high), i64::from(offset) + 4 * index)?;
            let low = self.with(Op::And, low, DWORD_ADDRESS)?;
            loaded.push(self.word(ValueKind::GuestWord([low, high]))?);
        }
        // Every address before any register is written: the destination may be the address.
        for (step, value) in (0u8..).zip(loaded) {
            self.write(instruction, Operand::Vgpr(data.wrapping_add(step)), value)?;
        }
        Ok(())
    }
}
