use super::refuse;
use crate::constants::FIELD_OPERAND;
use crate::model::gfx10::{self, Register};
use crate::model::{Error, Operand};

/// A source. Modifiers are lowered with the instruction's control.
pub(super) fn source(
    instruction: &gfx10::Instruction,
    operand: gfx10::Operand,
) -> Result<Operand, Error> {
    Ok(match operand.register {
        Register::Sgpr(number) => Operand::Sgpr(number),
        Register::Vgpr(number) => Operand::Vgpr(number),
        Register::VccLo => Operand::VccLo,
        Register::VccHi => Operand::VccHi,
        Register::M0 => Operand::M0,
        Register::ExecLo => Operand::ExecLo,
        Register::ExecHi => Operand::ExecHi,
        // Reads as 0 at any width.
        Register::Null => Operand::Constant(0),
        Register::Integer(value) => Operand::Constant(i32::from(value).cast_unsigned()),
        // One of them, 1/(2 pi), is not a gfx7 operand. Here they are all just their bits.
        Register::Float(bits) | Register::Literal(bits) => Operand::Constant(bits),
        Register::Scc => {
            return Err(refuse(
                instruction,
                FIELD_OPERAND,
                "SCC as a source has no rule",
            ));
        }
    })
}

pub(super) fn destination(
    instruction: &gfx10::Instruction,
    operand: gfx10::Operand,
) -> Result<Operand, Error> {
    match source(instruction, operand)? {
        Operand::Constant(_) => Err(refuse(
            instruction,
            FIELD_OPERAND,
            "a result that goes to the null register has no rule",
        )),
        register => Ok(register),
    }
}
