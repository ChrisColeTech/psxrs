use super::operand::{Sources, bits, byte, fixed, flag, vgpr};
use super::reader::Reader;
use super::scalar::blank;
use super::{Dialect, Encoding};
use crate::constants::{
    VOP1_BASE, VOP2_BASE, VOP2_MADAK, VOP2_MADMK, VOP2_READLANE, VOP2_WRITELANE,
};
use crate::model::{Class, Control, Error, Instruction, Operand};

/// VOP3 opcodes below this are the compares, whose destination is a scalar mask register.
const VOP3_COMPARE_END: u16 = 256;
/// VOP3 opcodes that also write a carry or scale flag (the VOP3b layout).
const VOP3_CARRY: [u16; 9] = [293, 294, 295, 296, 297, 298, 365, 366, 374];

/// VOP2, VOP1, VOPC, VOP3 and VINTRP.
pub(super) fn decode(
    reader: &mut Reader<'_>,
    dialect: &Dialect,
    encoding: Encoding,
    word: u32,
    offset: usize,
) -> Result<Instruction, Error> {
    let opcode = |raw: u32| dialect.opcode(encoding, raw, offset);
    Ok(match encoding {
        Encoding::Vop2 => {
            let raw = opcode(bits(word, 25, 6))?;
            let mut instruction = blank(offset, Class::Vop, raw + VOP2_BASE);
            let mut sources = Sources::new(reader);
            instruction.destination = vgpr(word, 17);
            instruction.sources[0] = sources.operand(bits(word, 0, 9))?;
            instruction.sources[1] = vgpr(word, 9);
            // `v_readlane_b32` and `v_writelane_b32` take their lane from a scalar source in
            // the VSRC1 field (Sea Islands ISA, VOP2 opcodes 1 and 2: "Src1 = Lane Select
            // (SGPR or M0)"; LLVM encodes `v_readlane_b32 s6, v1, 5` with VSRC1 0x85).
            if [VOP2_READLANE, VOP2_WRITELANE].contains(&raw) {
                instruction.sources[1] = fixed(bits(word, 9, 8));
            }
            if raw == VOP2_MADMK || raw == VOP2_MADAK {
                instruction.sources[2] = Operand::Constant(sources.literal()?);
            }
            instruction
        }
        Encoding::Vop1 => {
            let raw = opcode(bits(word, 9, 8))?;
            let mut instruction = blank(offset, Class::Vop, raw + VOP1_BASE);
            instruction.destination = vgpr(word, 17);
            instruction.sources[0] = Sources::new(reader).operand(bits(word, 0, 9))?;
            instruction
        }
        Encoding::Vopc => {
            let mut instruction = blank(offset, Class::Vop, opcode(bits(word, 17, 8))?);
            instruction.destination = Operand::VccLo;
            instruction.sources[0] = Sources::new(reader).operand(bits(word, 0, 9))?;
            instruction.sources[1] = vgpr(word, 9);
            instruction
        }
        Encoding::Vop3 => decode_vop3(reader, dialect, word, offset)?,
        _ => {
            let mut instruction = blank(offset, Class::Vintrp, opcode(bits(word, 16, 2))?);
            instruction.destination = vgpr(word, 18);
            instruction.sources[0] = vgpr(word, 0);
            instruction.control = Control::Interpolate {
                attribute: byte(word, 10, 6),
                channel: byte(word, 8, 2),
            };
            instruction
        }
    })
}

/// VOP3 is two dwords and takes no literal. Sources an opcode does not use are still recorded.
fn decode_vop3(
    reader: &mut Reader<'_>,
    dialect: &Dialect,
    word: u32,
    offset: usize,
) -> Result<Instruction, Error> {
    let opcode = dialect.opcode(Encoding::Vop3, bits(word, 17, 9), offset)?;
    let second = reader.word()?;
    let mut instruction = blank(offset, Class::Vop, opcode);
    instruction.destination = if opcode < VOP3_COMPARE_END {
        fixed(bits(word, 0, 8))
    } else {
        vgpr(word, 0)
    };
    instruction.sources[0] = fixed(bits(second, 0, 9));
    instruction.sources[1] = fixed(bits(second, 9, 9));
    instruction.sources[2] = fixed(bits(second, 18, 9));
    let carry = VOP3_CARRY.contains(&opcode);
    if carry {
        instruction.sources[3] = fixed(bits(word, 8, 7));
    }
    instruction.control = Control::Modifiers {
        absolute: if carry { 0 } else { byte(word, 8, 3) },
        negate: byte(second, 29, 3),
        clamp: !carry && flag(word, 11),
        output: byte(second, 27, 2),
    };
    Ok(instruction)
}
