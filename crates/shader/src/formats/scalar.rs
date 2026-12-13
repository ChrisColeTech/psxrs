use super::operand::{Sources, bits, fixed, flag};
use super::reader::Reader;
use super::{Dialect, Encoding};
use crate::constants::opcodes::smrd;
use crate::constants::{BYTE_TO_DWORD_SHIFT, FIELD_LITERAL, OPERAND_LITERAL};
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
            // SMRD addresses a pair of SGPRs or a buffer descriptor.
            let mut instruction = blank(offset, Class::Smrd, opcode(bits(word, 22, 5))?);
            instruction.destination = fixed(bits(word, 15, 7));
            instruction.sources[0] = fixed(bits(word, 9, 6) * 2);
            instruction.sources[1] = smrd_offset(reader, dialect, instruction.opcode, word)?;
            instruction
        }
    })
}

/// Both immediate forms count dwords. Only IMM=0 with the literal selector
/// extends the load; other register offsets supply bytes. Non-loads have no offset.
fn smrd_offset(
    reader: &mut Reader<'_>,
    dialect: &Dialect,
    opcode: u16,
    word: u32,
) -> Result<Operand, Error> {
    let field = bits(word, 0, 8);
    if flag(word, 8) {
        return Ok(Operand::Constant(field));
    }
    if field != OPERAND_LITERAL {
        return Ok(fixed(field));
    }
    let log2_count = match opcode {
        smrd::S_LOAD_DWORD..=smrd::S_LOAD_DWORDX16 => opcode - smrd::S_LOAD_DWORD,
        smrd::S_BUFFER_LOAD_DWORD..=smrd::S_BUFFER_LOAD_DWORDX16 => {
            opcode - smrd::S_BUFFER_LOAD_DWORD
        }
        _ => return Ok(fixed(field)),
    };
    let at = reader.offset();
    let first = reader.literal()?;
    // The wave path computes a u32 byte offset for each word. Refuse a span
    // it cannot represent before either path can wrap to unrelated guest data.
    let count = 1u32 << log2_count;
    if first > (u32::MAX >> BYTE_TO_DWORD_SHIFT) - (count - 1) {
        return Err(Error::decode(
            dialect.generation,
            at,
            FIELD_LITERAL,
            format!("SMRD at dword {first:#x} spans {count} words beyond 32-bit byte offsets"),
        ));
    }
    Ok(Operand::Constant(first))
}
