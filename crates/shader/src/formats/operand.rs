use super::reader::Reader;
use crate::constants::{
    OPERAND_EXEC_HI, OPERAND_EXEC_LO, OPERAND_EXECZ, OPERAND_FLOAT_FIRST, OPERAND_FLOATS,
    OPERAND_LAST, OPERAND_LITERAL, OPERAND_M0, OPERAND_NEGATIVE_LAST, OPERAND_POSITIVE_LAST,
    OPERAND_SCC, OPERAND_SGPR_LAST, OPERAND_TAGGED, OPERAND_VCC_HI, OPERAND_VCC_LO, OPERAND_VCCZ,
    OPERAND_VGPR_FIRST, OPERAND_ZERO,
};
use crate::model::{Error, Operand};

/// Extracts `width` bits of `word` starting at bit `shift`.
pub(super) fn bits(word: u32, shift: u32, width: u32) -> u32 {
    (word >> shift) & ((1 << width) - 1)
}

pub(super) fn flag(word: u32, bit: u32) -> bool {
    word & (1 << bit) != 0
}

/// A field already known to fit eight bits (a register number or a small mask).
pub(super) fn byte(word: u32, shift: u32, width: u32) -> u8 {
    bits(word, shift, width.min(8)) as u8
}

pub(super) fn vgpr(word: u32, shift: u32) -> Operand {
    Operand::Vgpr(byte(word, shift, 8))
}

/// A source or scalar-destination operand number without a literal (0..=511).
pub(super) fn fixed(number: u32) -> Operand {
    let float_last = OPERAND_FLOAT_FIRST + OPERAND_FLOATS.len() as u32 - 1;
    match number {
        0..=OPERAND_SGPR_LAST => Operand::Sgpr(number as u8),
        OPERAND_VCC_LO => Operand::VccLo,
        OPERAND_VCC_HI => Operand::VccHi,
        OPERAND_M0 => Operand::M0,
        OPERAND_EXEC_LO => Operand::ExecLo,
        OPERAND_EXEC_HI => Operand::ExecHi,
        OPERAND_ZERO..=OPERAND_POSITIVE_LAST => Operand::Constant(number - OPERAND_ZERO),
        value if (OPERAND_POSITIVE_LAST + 1..=OPERAND_NEGATIVE_LAST).contains(&value) => {
            Operand::Constant(OPERAND_POSITIVE_LAST.wrapping_sub(value))
        }
        value if (OPERAND_FLOAT_FIRST..=float_last).contains(&value) => {
            Operand::Constant(OPERAND_FLOATS[(value - OPERAND_FLOAT_FIRST) as usize])
        }
        OPERAND_VCCZ => Operand::Vccz,
        OPERAND_EXECZ => Operand::Execz,
        OPERAND_SCC => Operand::Scc,
        OPERAND_VGPR_FIRST..=OPERAND_LAST => Operand::Vgpr((number - OPERAND_VGPR_FIRST) as u8),
        other => Operand::Special(other as u16),
    }
}

/// Source operands of one instruction. At most one literal dword follows an instruction, so the
/// first operand numbered 255 reads it and later ones share it.
pub(super) struct Sources<'r, 'a> {
    reader: &'r mut Reader<'a>,
    literal: Option<u32>,
}

impl<'r, 'a> Sources<'r, 'a> {
    pub fn new(reader: &'r mut Reader<'a>) -> Self {
        Self {
            reader,
            literal: None,
        }
    }

    pub fn literal(&mut self) -> Result<u32, Error> {
        if let Some(literal) = self.literal {
            return Ok(literal);
        }
        let literal = self.reader.literal()?;
        self.literal = Some(literal);
        Ok(literal)
    }

    pub fn operand(&mut self, number: u32) -> Result<Operand, Error> {
        if number == OPERAND_LITERAL {
            return self.literal().map(Operand::Constant);
        }
        // Like the literal, operand 249 is followed by one dword; what it denotes is unknown.
        if number == OPERAND_TAGGED {
            return self.literal().map(Operand::Tagged);
        }
        Ok(fixed(number))
    }
}
