//! VOP3P: packed 16-bit math and the mixed-precision multiply-adds. Two dwords and perhaps a
//! literal; the fields as LLVM's `VOP3Pe_gfx10` lays them out.

use super::Site;
use super::operand::{Sources, vgpr};
use crate::constants::gfx10::{FLOATS, HALF_FLOATS, VOP3P_RESERVED};
use crate::formats::operand::{bits, byte, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Control, Encoding, Instruction, Operand, Register};

/// Bit 14 of the first word is source 2's `op_sel_hi`; sources 0 and 1 have bits 27 and 28
/// of the second word.
const OP_SEL_HI_TWO: u32 = 14;
const OP_SEL_HI_FIRST: u32 = 27;

/// An inline float that a 16-bit source reads: its 16-bit form.
pub(super) fn half_constant(operand: &mut Operand) {
    if let Register::Float(bits) = operand.register
        && let Some(index) = FLOATS.iter().position(|float| *float == bits)
    {
        operand.register = Register::Float(HALF_FLOATS[index]);
    }
}

pub(super) fn decode(reader: &mut Reader<'_>, site: Site, word: u32) -> Result<Instruction, Error> {
    site.clear(word, VOP3P_RESERVED, "VOP3P")?;
    let raw = bits(word, 16, 7);
    let operation = site.operation(Encoding::Vop3p, raw)?;
    let mut instruction = site.instruction(Encoding::Vop3p, raw, operation);
    let extra = reader.word()?;
    instruction.destination = Some(vgpr(site, word, 0, 1)?);
    let op_sel_hi = byte(extra, OP_SEL_HI_FIRST, 2) | u8::from(flag(word, OP_SEL_HI_TWO)) << 2;
    instruction.control = Control::Packed {
        op_sel: byte(word, 11, 3),
        op_sel_hi,
        neg_lo: byte(extra, 29, 3),
        neg_hi: byte(word, 8, 3),
        clamp: flag(word, 15),
    };
    let mut sources = Sources::new(reader, site);
    for (index, width) in operation.inputs.into_iter().enumerate() {
        let number = bits(extra, 9 * index as u32, 9);
        if width == 0 {
            continue;
        }
        let mut operand = sources.operand(number, width)?;
        let half = operation.has('p') || (operation.has('h') && op_sel_hi >> index & 1 != 0);
        if half {
            half_constant(&mut operand);
        }
        instruction.sources.push(operand);
    }
    Ok(instruction)
}
