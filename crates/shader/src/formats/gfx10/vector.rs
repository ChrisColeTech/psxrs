use super::Site;
use super::operand::{Sources, fixed, scalar_destination, vgpr};
use super::{dpp, sdwa};
use crate::constants::FIELD_MODIFIERS;
use crate::constants::gfx10::{DPP16, MASK_WIDTH, SDWA, VCC_LO};
use crate::formats::operand::{bits, byte};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Control, Encoding, Instruction, Operand, Operation};

/// Sets a source's modifiers, if its opcode has them.
pub(super) fn modify(
    site: Site,
    operation: &Operation,
    operand: &mut Operand,
    absolute: bool,
    negate: bool,
) -> Result<(), Error> {
    if (absolute && !operation.has('a')) || (negate && !operation.has('n')) {
        let text = format!("{} has no such source modifier", operation.mnemonic);
        return Err(site.refuse(FIELD_MODIFIERS, text));
    }
    (operand.absolute, operand.negate) = (absolute, negate);
    Ok(())
}

pub(super) fn result_modifiers(
    site: Site,
    operation: &Operation,
    output: u8,
    clamp: bool,
) -> Result<(), Error> {
    if (output != 0 || clamp) && !operation.has('o') {
        let text = format!("{} has no result modifier", operation.mnemonic);
        return Err(site.refuse(FIELD_MODIFIERS, text));
    }
    Ok(())
}

/// VOP1, VOP2, VOPC and VINTRP.
pub(super) fn decode(
    reader: &mut Reader<'_>,
    site: Site,
    encoding: Encoding,
    word: u32,
) -> Result<Instruction, Error> {
    let opcode = match encoding {
        Encoding::Vop1 => bits(word, 9, 8),
        Encoding::Vop2 => bits(word, 25, 6),
        Encoding::Vopc => bits(word, 17, 8),
        _ => bits(word, 16, 2),
    };
    let operation = site.operation(encoding, opcode)?;
    let mut instruction = site.instruction(encoding, opcode, operation);
    let mask = site.wave.dwords(MASK_WIDTH);
    let output = site.wave.dwords(operation.output);
    instruction.destination = match encoding {
        // gfx10 v_cmpx_* writes EXEC alone; gfx7 also writes the mask register.
        Encoding::Vopc if operation.writes_only_exec() => None,
        Encoding::Vopc => Some(fixed(site, VCC_LO, mask)?),
        Encoding::Vintrp => Some(vgpr(site, word, 18, output)?),
        _ if operation.has('r') => Some(scalar_destination(site, bits(word, 17, 8), output)?),
        _ => Some(vgpr(site, word, 17, output)?),
    };
    if encoding == Encoding::Vintrp {
        instruction.sources.push(vgpr(site, word, 0, 1)?);
        instruction.control = Control::Interpolate {
            attribute: byte(word, 10, 6),
            channel: byte(word, 8, 2),
        };
        return Ok(instruction);
    }
    let first = bits(word, 0, 9);
    let literal = operation.has('K') || operation.has('k');
    if first == SDWA {
        sdwa::decode(reader.word()?, site, word, &mut instruction)?;
    } else if first == DPP16 && !literal {
        dpp::decode(reader.word()?, site, word, &mut instruction)?;
    } else {
        let mut sources = Sources::new(reader, site);
        instruction.sources.push(sources.operand(first, 1)?);
        if operation.has('K') {
            instruction.sources.push(sources.literal()?);
        }
        if encoding != Encoding::Vop1 {
            instruction.sources.push(vgpr(site, word, 9, 1)?);
        }
        if operation.has('k') {
            instruction.sources.push(sources.literal()?);
        }
    }
    // The short forms read their mask, and write their carry, in VCC.
    if operation.inputs[2] > 0 {
        instruction.sources.push(fixed(site, VCC_LO, mask)?);
    }
    if operation.has('c') {
        instruction.carry = Some(fixed(site, VCC_LO, mask)?);
    }
    Ok(instruction)
}
