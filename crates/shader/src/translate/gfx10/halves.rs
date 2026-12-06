//! Reading and writing one 16-bit half of a register. On gfx10 a 16-bit result never clears
//! the half it doesn't write (LLVM `GCNSubtarget::zeroesHigh16BitsOfDest`: "On gfx10, all
//! 16-bit instructions preserve the high bits"; rps5e `write_vgpr_half`).

use crate::model::{BinaryOp as Op, Error, Instruction, ValueId};
use crate::translate::Translator;
use crate::translate::registers::Slot;

pub(super) const HALF_BITS: u32 = 16;
pub(super) const HALF_MASK: u32 = 0xffff;

impl Translator<'_> {
    /// The 16 bits of one half of source `index`, in the low half of a word.
    pub(super) fn source_half(
        &mut self,
        instruction: &Instruction,
        index: usize,
        high: bool,
    ) -> Result<ValueId, Error> {
        let word = self.read(instruction, instruction.sources[index])?;
        let word = match high {
            true => self.with(Op::ShiftRightLogical, word, HALF_BITS)?,
            false => word,
        };
        self.with(Op::And, word, HALF_MASK)
    }

    /// A 16-bit result in one half of the destination, the other half kept. A register
    /// nothing has written has no half a program can read; its other half is 0 here.
    pub(super) fn in_half(
        &mut self,
        instruction: &Instruction,
        half: ValueId,
        high: bool,
    ) -> Result<ValueId, Error> {
        let destination = instruction.destination;
        let old = match self.registers.slot(destination).cloned() {
            None | Some(Slot::Undefined | Slot::Missing(_)) => self.constant(0)?,
            Some(_) => self.read(instruction, destination)?,
        };
        let (kept, shift) = match high {
            true => (HALF_MASK, HALF_BITS),
            false => (HALF_MASK << HALF_BITS, 0),
        };
        let kept = self.with(Op::And, old, kept)?;
        let placed = self.with(Op::ShiftLeft, half, shift)?;
        self.binary(Op::Or, kept, placed)
    }
}
