//! Vector integer add and subtract. Every form writes its carry or borrow to a mask register:
//! VCC in the short encoding, a named register in the long one.

use super::Translator;
use crate::constants::COMPARE_LESS;
use crate::constants::opcodes::vop;
use crate::model::{BinaryOp, Control, Domain, Error, Instruction, Operand};

/// The opcode, whether it subtracts, whether the operands are swapped, and whether it takes a
/// carry or borrow in.
const FORMS: [(u16, bool, bool, bool); 5] = [
    (vop::V_ADD_I32, false, false, false),
    (vop::V_SUB_I32, true, false, false),
    (vop::V_SUBREV_I32, true, true, false),
    (vop::V_ADDC_U32, false, false, true),
    (vop::V_SUBBREV_U32, true, true, true),
];

pub(super) fn has_translation(opcode: u16) -> bool {
    FORMS.iter().any(|row| row.0 == opcode)
}

impl Translator<'_> {
    pub(super) fn carry(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Some((_, subtract, swapped, chained)) =
            FORMS.iter().find(|row| row.0 == instruction.opcode)
        else {
            return Err(self.untranslated(instruction));
        };
        let long = matches!(instruction.control, Control::Modifiers { .. });
        let (flag_out, flag_in) = if long {
            (instruction.sources[3], instruction.sources[2])
        } else {
            (Operand::VccLo, Operand::VccLo)
        };
        let first = self.source(instruction, 0, false)?;
        let second = self.source(instruction, 1, false)?;
        let (left, right) = if *swapped {
            (second, first)
        } else {
            (first, second)
        };
        let op = if *subtract {
            BinaryOp::Subtract
        } else {
            BinaryOp::Add
        };
        let unsigned = Domain::Unsigned;
        let partial = self.binary(op, left, right)?;
        // An addition carries when the sum wrapped below an operand; a subtraction borrows
        // when the right operand is the larger.
        let mut flag = if *subtract {
            self.compare_values(unsigned, COMPARE_LESS, left, right)?
        } else {
            self.compare_values(unsigned, COMPARE_LESS, partial, left)?
        };
        let mut result = partial;
        if *chained {
            let incoming = self.mask(instruction, flag_in)?;
            let (one, zero) = (self.constant(1)?, self.constant(0)?);
            let step = self.select(incoming, one, zero)?;
            result = self.binary(op, partial, step)?;
            // The second step overflows only when the first did not: the two are exclusive.
            let again = if *subtract {
                self.compare_values(unsigned, COMPARE_LESS, partial, step)?
            } else {
                self.compare_values(unsigned, COMPARE_LESS, result, partial)?
            };
            flag = self.or(flag, again)?;
        }
        let lane = self.exec(instruction)?;
        let flag = self.and(lane, flag)?;
        self.write(instruction, instruction.destination, result)?;
        self.write_mask(instruction, flag_out, flag)
    }
}
