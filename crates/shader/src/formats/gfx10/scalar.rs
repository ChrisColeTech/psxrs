use super::Site;
use super::operand::{Sources, fixed, scalar_destination};
use crate::constants::gfx10_opcodes::sopp;
use crate::formats::operand::{bits, byte, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Control, Encoding, Instruction};

/// The second SMEM dword between the offset and the scalar offset register.
const SMEM_RESERVED: u32 = 0x01e0_0000;
/// Bits 13 and 15 of the first SMEM dword.
const SMEM_RESERVED_FIRST: u32 = 0x0000_a000;
const SMEM_OFFSET_BITS: u32 = 21;
/// `s_sendmsg` uses bits 0 to 9.
const MESSAGE_RESERVED: u32 = 0xfc00;

/// SOP2, SOP1, SOPC, SOPP (one dword and perhaps a literal) and SMEM (two dwords).
pub(super) fn decode(
    reader: &mut Reader<'_>,
    site: Site,
    encoding: Encoding,
    word: u32,
) -> Result<Instruction, Error> {
    let opcode = match encoding {
        Encoding::Sop2 => bits(word, 23, 7),
        Encoding::Sop1 => bits(word, 8, 8),
        Encoding::Sopc | Encoding::Sopp => bits(word, 16, 7),
        Encoding::Sopk => bits(word, 23, 5),
        _ => bits(word, 18, 8),
    };
    let operation = site.operation(encoding, opcode)?;
    let mut instruction = site.instruction(encoding, opcode, operation);
    let [first, second, _] = operation.inputs;
    match encoding {
        Encoding::Sopp => instruction.control = program_control(site, opcode, word)?,
        Encoding::Sopk => {
            let register = bits(word, 16, 7);
            let output = scalar_destination(site, register, operation.output)?;
            instruction.destination = Some(output);
            instruction.control = Control::Immediate(bits(word, 0, 16) as u16);
        }
        Encoding::Smem => {
            site.clear(word, SMEM_RESERVED_FIRST, "SMEM")?;
            let offset = reader.word()?;
            site.clear(offset, SMEM_RESERVED, "SMEM offset")?;
            let data = bits(word, 6, 7);
            instruction.destination = Some(scalar_destination(site, data, operation.output)?);
            // The base field counts pairs of registers.
            instruction
                .sources
                .push(fixed(site, bits(word, 0, 6) * 2, first)?);
            instruction
                .sources
                .push(scalar_destination(site, bits(offset, 25, 7), 1)?);
            let spare = u32::BITS - SMEM_OFFSET_BITS;
            instruction.control = Control::ScalarMemory {
                offset: (offset << spare).cast_signed() >> spare,
                globally_coherent: flag(word, 16),
                device_coherent: flag(word, 14),
            };
        }
        _ => {
            if operation.output > 0 {
                let register = bits(word, 16, 7);
                let output = scalar_destination(site, register, operation.output)?;
                instruction.destination = Some(output);
            }
            let mut sources = Sources::new(reader, site);
            // `s_getpc_b64` reads no source.
            if first > 0 {
                let input = sources.scalar_operand(bits(word, 0, 8), first)?;
                instruction.sources.push(input);
            }
            if second > 0 {
                let input = sources.scalar_operand(bits(word, 8, 8), second)?;
                instruction.sources.push(input);
            }
        }
    }
    Ok(instruction)
}

/// The SOPP immediate, split into fields where the opcode has them.
fn program_control(site: Site, opcode: u32, word: u32) -> Result<Control, Error> {
    Ok(match u16::try_from(opcode) {
        Ok(sopp::S_WAITCNT) => Control::Wait {
            vector_memory: byte(word, 0, 4) | byte(word, 14, 2) << 4,
            export: byte(word, 4, 3),
            scalar_memory: byte(word, 8, 6),
        },
        Ok(sopp::S_SENDMSG) => {
            site.clear(word, MESSAGE_RESERVED, "s_sendmsg")?;
            Control::Message {
                id: byte(word, 0, 4),
                operation: byte(word, 4, 3),
                stream: byte(word, 8, 2),
            }
        }
        _ => Control::Immediate(bits(word, 0, 16) as u16),
    })
}
