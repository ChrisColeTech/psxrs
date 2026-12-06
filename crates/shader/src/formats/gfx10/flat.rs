//! FLAT, two dwords: loads through a 64-bit address. Only the global segment is read: with a
//! scalar base (`saddr`) the address is that SGPR pair plus the 32-bit VGPR, unsigned, plus
//! the signed 12-bit offset; with `off` it is the VGPR pair plus the offset. The flat and
//! scratch segments are refused by name.

use super::Site;
use super::operand::{fixed, vgpr};
use crate::constants::gfx10::{FIELD_FLAT, NULL};
use crate::formats::operand::{bits, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Control, Encoding, Instruction};

const GLOBAL: u32 = 2;
const DEVICE_COHERENT: u32 = 12;
const SHARE: u32 = 13;
const GLOBALLY_COHERENT: u32 = 16;
const SYSTEM_COHERENT: u32 = 17;
/// Bits 25 and 55 (the second dword's 23), which gfx10 keeps clear.
const RESERVED_FIRST: u32 = 0x0200_0000;
const RESERVED_SECOND: u32 = 0x0080_0000;

/// The destination, then the address VGPR and the SGPR pair; `Control::Immediate` holds the
/// 12-bit offset as it is encoded.
pub(super) fn decode(reader: &mut Reader<'_>, site: Site, word: u32) -> Result<Instruction, Error> {
    let second = reader.word()?;
    let opcode = bits(word, 18, 7);
    let operation = site.operation(Encoding::Flat, opcode)?;
    let mut instruction = site.instruction(Encoding::Flat, opcode, operation);
    site.clear(word, RESERVED_FIRST, "FLAT")?;
    site.clear(second, RESERVED_SECOND, "FLAT")?;
    let refuse = |what: &str| {
        let text = format!("{}: {what} has no rule", operation.mnemonic);
        Err(site.refuse(FIELD_FLAT, text))
    };
    if bits(word, 14, 2) != GLOBAL {
        return refuse("a flat or scratch address");
    }
    if flag(word, SHARE) {
        return refuse("a load into the data share");
    }
    let flags = [DEVICE_COHERENT, GLOBALLY_COHERENT, SYSTEM_COHERENT];
    if flags.iter().any(|bit| flag(word, *bit)) {
        return refuse("glc, slc or dlc");
    }
    let saddr = bits(second, 16, 7);
    instruction.destination = Some(vgpr(site, second, 24, operation.output)?);
    // With `off` the whole 64-bit address is the VGPR pair, and there is no second source.
    if saddr == NULL {
        instruction.sources.push(vgpr(site, second, 0, 2)?);
    } else {
        instruction.sources.push(vgpr(site, second, 0, 1)?);
        instruction.sources.push(fixed(site, saddr, 2)?);
    }
    instruction.control = Control::Immediate(bits(word, 0, 12) as u16);
    Ok(instruction)
}
