use super::Site;
use super::operand::{Sources, scalar_destination, vgpr};
use super::vector::{modify, result_modifiers};
use crate::constants::FIELD_MODIFIERS;
use crate::constants::gfx10::{
    FIELD_FORM, INTEGER_ZERO, MASK_WIDTH, VOP3_VOP1_BASE, VOP3_VOP1_END, VOP3_VOP2_BASE,
    VOP3_VOP2_END,
};
use crate::formats::operand::{bits, byte, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Control, Encoding, Instruction, Operation};

/// Bits 11 to 14: which half of a 16-bit operand is used.
const OPERAND_HALVES: u32 = 0x0000_7800;

/// The row behind a number in the VOP3 space, which repeats the short opcodes.
fn operation(site: Site, raw: u32) -> Result<&'static Operation, Error> {
    let number = raw as u16;
    let (encoding, base) = match number {
        0..VOP3_VOP2_BASE => (Encoding::Vopc, 0),
        VOP3_VOP2_BASE..VOP3_VOP2_END => (Encoding::Vop2, VOP3_VOP2_BASE),
        VOP3_VOP1_BASE..VOP3_VOP1_END => (Encoding::Vop1, VOP3_VOP1_BASE),
        _ => return site.operation(Encoding::Vop3, raw),
    };
    let operation = super::find(encoding, u32::from(number - base))
        .ok_or_else(|| site.unsupported(Encoding::Vop3, raw))?;
    if !operation.has('l') {
        let text = format!("{} in VOP3 form is not read", operation.mnemonic);
        return Err(site.refuse(FIELD_FORM, text));
    }
    Ok(operation)
}

/// VOP3: two dwords and, new on gfx10, perhaps a literal.
pub(super) fn decode(reader: &mut Reader<'_>, site: Site, word: u32) -> Result<Instruction, Error> {
    let raw = bits(word, 16, 10);
    let operation = operation(site, raw)?;
    let mut instruction = site.instruction(Encoding::Vop3, raw, operation);
    let extra = reader.word()?;
    let width = site.wave.dwords(operation.output);
    instruction.destination = Some(match operation.has('r') {
        // `v_readlane_b32` writes a scalar register.
        true => scalar_destination(site, bits(word, 0, 8), operation.output)?,
        false => vgpr(site, word, 0, width)?,
    });
    let (output, clamp) = (byte(extra, 27, 2), flag(word, 15));
    result_modifiers(site, operation, output, clamp)?;
    let mut absolute = byte(word, 8, 3);
    let mut halves = 0;
    if operation.has('c') {
        let mask = site.wave.dwords(MASK_WIDTH);
        instruction.carry = Some(scalar_destination(site, bits(word, 8, 7), mask)?);
        absolute = 0;
    } else if operation.has('f') || operation.has('F') || operation.has('L') {
        halves = byte(word, 11, 4);
    } else {
        site.clear(word, OPERAND_HALVES, "VOP3 operand halves")?;
    }
    instruction.control = Control::Output {
        output,
        clamp,
        halves,
    };
    let mut sources = Sources::new(reader, site);
    for (index, width) in operation.inputs.into_iter().enumerate() {
        let number = bits(extra, 9 * index as u32, 9);
        let negate = flag(extra, 29 + index as u32);
        let absolute = absolute >> index & 1 != 0;
        let modified = absolute || negate;
        let refuse = |reason: &str| {
            let text = format!("{} source {index}: {reason}", operation.mnemonic);
            site.refuse(FIELD_MODIFIERS, text)
        };
        if width == 0 {
            // The console's compiler leaves an unused source 0; LLVM writes the constant 0.
            if modified || (number != 0 && number != INTEGER_ZERO) {
                return Err(refuse("the opcode has none"));
            }
            continue;
        }
        if width == MASK_WIDTH && (modified || number >= INTEGER_ZERO) {
            return Err(refuse("a lane mask is an unmodified scalar register"));
        }
        let mut operand = sources.operand(number, site.wave.dwords(width))?;
        modify(site, operation, &mut operand, absolute, negate)?;
        instruction.sources.push(operand);
    }
    Ok(instruction)
}
