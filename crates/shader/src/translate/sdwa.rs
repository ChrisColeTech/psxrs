//! gfx10 SDWA (sub-dword addressing). Each source is a byte or word of its register, shifted
//! down and extended with its sign or with zeros; the operation runs on those words, as it
//! does on whole registers; its result goes to a byte or word of the destination, with the
//! other bits zero, the sign of the part, or the destination's old bits (ISA text, "SDWA").
//! The selected words and the unplaced result live in `Operand::Selected` slots for the one
//! instruction, so every operation with a rule has the SDWA form too.

use super::Translator;
use super::registers::Slot;
use crate::constants::gfx10::FIELD_SDWA;
use crate::model::gfx10::SdwaUnused;
use crate::model::{
    BinaryOp as Op, Error, Instruction, Operand, Sdwa, SdwaSource, ValueId, sdwa_field,
};

const WORD_BITS: u32 = 32;
/// The slot of the result before it is placed.
const RESULT: u8 = 2;

fn low_mask(width: u32) -> u32 {
    (1 << width) - 1
}

impl Translator<'_> {
    pub(super) fn sdwa(&mut self, instruction: &Instruction, sdwa: Sdwa) -> Result<(), Error> {
        let mut operation = *instruction;
        operation.control = sdwa.operation();
        for (index, source) in (0_u8..).zip(sdwa.sources) {
            // A whole word has no sign to extend.
            if source.field().is_none() {
                continue;
            }
            let value = self.read(instruction, instruction.sources[usize::from(index)])?;
            let part = self.selected(value, source)?;
            self.registers.selected[usize::from(index)] = Slot::Value(part);
            operation.sources[usize::from(index)] = Operand::Selected(index);
        }
        let placed = sdwa_field(sdwa.destination).is_some();
        if placed {
            // The operation writes its whole result here; a multiply-add reads the old word.
            let old = self.registers.slot(instruction.destination).cloned();
            self.registers.selected[usize::from(RESULT)] = old.unwrap_or(Slot::Undefined);
            operation.destination = Operand::Selected(RESULT);
        }
        let outcome = self.operation(&operation).and_then(|()| {
            if !placed {
                return Ok(());
            }
            let result = self.fetch(instruction, Operand::Selected(RESULT))?;
            let word = self.placed(instruction, sdwa, result)?;
            self.write(instruction, instruction.destination, word)
        });
        for index in 0..=RESULT {
            self.forget(Operand::Selected(index));
        }
        outcome
    }

    /// A source's selected part as a word.
    fn selected(&mut self, value: ValueId, source: SdwaSource) -> Result<ValueId, Error> {
        let Some((shift, width)) = source.field() else {
            return Ok(value);
        };
        if source.sign {
            let up = self.with(Op::ShiftLeft, value, WORD_BITS - shift - width)?;
            return self.with(Op::ShiftRightArithmetic, up, WORD_BITS - width);
        }
        let down = self.with(Op::ShiftRightLogical, value, shift)?;
        self.with(Op::And, down, low_mask(width))
    }

    /// The result in its part of the destination word.
    fn placed(
        &mut self,
        instruction: &Instruction,
        sdwa: Sdwa,
        result: ValueId,
    ) -> Result<ValueId, Error> {
        let Some((shift, width)) = sdwa_field(sdwa.destination) else {
            return Ok(result);
        };
        if sdwa.unused == SdwaUnused::SignExtend {
            let up = self.with(Op::ShiftLeft, result, WORD_BITS - width)?;
            return self.with(Op::ShiftRightArithmetic, up, WORD_BITS - width - shift);
        }
        let field = self.with(Op::And, result, low_mask(width))?;
        let field = self.with(Op::ShiftLeft, field, shift)?;
        if sdwa.unused == SdwaUnused::Pad {
            return Ok(field);
        }
        if !matches!(instruction.destination, Operand::Vgpr(_)) {
            let reason = "keeps bits of a destination that is not a vector register";
            return Err(self.error(instruction, FIELD_SDWA, reason));
        }
        let old = self.read(instruction, instruction.destination)?;
        let kept = self.with(Op::And, old, !(low_mask(width) << shift))?;
        self.binary(Op::Or, kept, field)
    }
}
