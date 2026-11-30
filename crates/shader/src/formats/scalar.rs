use super::operand::{Sources, bits, fixed, flag};
use super::reader::Reader;
use super::{Dialect, Encoding};
use crate::model::{Class, Control, Error, Instruction, Operand};

pub(super) fn blank(offset: usize, class: Class, opcode: u16) -> Instruction {
    Instruction {
        offset,
        dwords: 1,
        class,
        opcode,
        destination: Operand::None,
        sources: [Operand::None; 4],
        control: Control::None,
    }
}

/// SOP2, SOPK, SOP1, SOPC, SOPP and SMRD: one dword, plus a literal when a source asks for it.
pub(super) fn decode(
    reader: &mut Reader<'_>,
    dialect: &Dialect,
    encoding: Encoding,
    word: u32,
    offset: usize,
) -> Result<Instruction, Error> {
    let opcode = |raw: u32| dialect.opcode(encoding, raw, offset);
    let immediate = Control::Immediate(bits(word, 0, 16) as u16);
    let destination = fixed(bits(word, 16, 7));
    let mut sources = Sources::new(reader);
    Ok(match encoding {
        Encoding::Sop2 => {
            let mut instruction = blank(offset, Class::Sop2, opcode(bits(word, 23, 7))?);
            instruction.destination = destination;
            instruction.sources[0] = sources.operand(bits(word, 0, 8))?;
            instruction.sources[1] = sources.operand(bits(word, 8, 8))?;
            instruction
        }
        Encoding::Sopk => {
            let mut instruction = blank(offset, Class::Sopk, opcode(bits(word, 23, 5))?);
            instruction.destination = destination;
            instruction.control = immediate;
            instruction
        }
        Encoding::Sop1 => {
            let mut instruction = blank(offset, Class::Sop1, opcode(bits(word, 8, 8))?);
            instruction.destination = destination;
            instruction.sources[0] = sources.operand(bits(word, 0, 8))?;
            instruction
        }
        Encoding::Sopc => {
            let mut instruction = blank(offset, Class::Sopc, opcode(bits(word, 16, 7))?);
            instruction.sources[0] = sources.operand(bits(word, 0, 8))?;
            instruction.sources[1] = sources.operand(bits(word, 8, 8))?;
            instruction
        }
        Encoding::Sopp => {
            let mut instruction = blank(offset, Class::Sopp, opcode(bits(word, 16, 7))?);
            instruction.control = immediate;
            instruction
        }
        _ => {
            // SMRD: the base is a pair of SGPRs; the offset is an SGPR or an immediate dword count.
            let mut instruction = blank(offset, Class::Smrd, opcode(bits(word, 22, 5))?);
            instruction.destination = fixed(bits(word, 15, 7));
            instruction.sources[0] = fixed(bits(word, 9, 6) * 2);
            instruction.sources[1] = if flag(word, 8) {
                Operand::Constant(bits(word, 0, 8))
            } else {
                fixed(bits(word, 0, 8))
            };
            instruction
        }
    })
}
