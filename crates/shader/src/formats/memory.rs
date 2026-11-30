use super::operand::{bits, byte, fixed, flag, vgpr};
use super::reader::Reader;
use super::scalar::blank;
use super::{Dialect, Encoding};
use crate::model::{
    BufferControl, Class, Control, Error, ExportControl, ImageControl, Instruction,
};

/// Descriptor operands name the first of four SGPRs.
const DESCRIPTOR_STRIDE: u32 = 4;

/// DS, MUBUF, MTBUF, MIMG and EXP: always two dwords, never a literal.
pub(super) fn decode(
    reader: &mut Reader<'_>,
    dialect: &Dialect,
    encoding: Encoding,
    word: u32,
    offset: usize,
) -> Result<Instruction, Error> {
    let opcode = |raw: u32| dialect.opcode(encoding, raw, offset);
    let second = reader.word()?;
    let buffer = |data_format: u8, number_format: u8| {
        Control::Buffer(BufferControl {
            offset: bits(word, 0, 12) as u16,
            offset_enable: flag(word, 12),
            index_enable: flag(word, 13),
            globally_coherent: flag(word, 14),
            address64: flag(word, 15),
            system_coherent: flag(second, 22),
            texture_fail: flag(second, 23),
            data_format,
            number_format,
        })
    };
    // The data register, then address, resource and a third class-specific source.
    let memory = |class: Class, opcode: u16, third| {
        let mut instruction = blank(offset, class, opcode);
        instruction.destination = vgpr(second, 8);
        instruction.sources[0] = vgpr(second, 0);
        instruction.sources[1] = fixed(bits(second, 16, 5) * DESCRIPTOR_STRIDE);
        instruction.sources[2] = third;
        instruction
    };
    Ok(match encoding {
        Encoding::Mubuf => {
            let wide = if dialect.wide_buffer_opcode {
                bits(word, 25, 1) << 7
            } else {
                0
            };
            let opcode = opcode(bits(word, 18, 7) | wide)?;
            let mut instruction = memory(Class::Mubuf, opcode, fixed(bits(second, 24, 8)));
            instruction.control = buffer(0, 0);
            instruction
        }
        Encoding::Mtbuf => {
            let opcode = opcode(bits(word, 16, 3))?;
            let mut instruction = memory(Class::Mtbuf, opcode, fixed(bits(second, 24, 8)));
            instruction.control = buffer(byte(word, 19, 4), byte(word, 23, 3));
            instruction
        }
        Encoding::Mimg => {
            let sampler = fixed(bits(second, 21, 5) * DESCRIPTOR_STRIDE);
            let mut instruction = memory(Class::Mimg, opcode(bits(word, 18, 7))?, sampler);
            instruction.control = Control::Image(ImageControl {
                data_mask: byte(word, 8, 4),
                unnormalized: flag(word, 12),
                globally_coherent: flag(word, 13),
                declare_array: flag(word, 14),
                short_descriptor: flag(word, 15),
                texture_fail: flag(word, 16),
                lod_warning: flag(word, 17),
                system_coherent: flag(word, 25),
            });
            instruction
        }
        Encoding::Ds => {
            // Both 8-bit offsets travel in the immediate; sources are address, data0, data1.
            let mut instruction = blank(offset, Class::Ds, opcode(bits(word, 18, 8))?);
            instruction.destination = vgpr(second, 24);
            instruction.sources[0] = vgpr(second, 0);
            instruction.sources[1] = vgpr(second, 8);
            instruction.sources[2] = vgpr(second, 16);
            instruction.control = Control::Immediate(bits(word, 0, 16) as u16);
            instruction
        }
        _ => {
            let mut instruction = blank(offset, Class::Exp, opcode(0)?);
            for (index, source) in instruction.sources.iter_mut().enumerate() {
                *source = vgpr(second, 8 * index as u32);
            }
            instruction.control = Control::Export(ExportControl {
                enable: byte(word, 0, 4),
                target: byte(word, 4, 6),
                compressed: flag(word, 10),
                done: flag(word, 11),
                valid_mask: flag(word, 12),
            });
            instruction
        }
    })
}
