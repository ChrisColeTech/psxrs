//! DS: the data share, two dwords. The first holds the two 8-bit offsets, the GDS bit and the
//! opcode; the second the address, the two data registers and the destination. A form with
//! one offset reads the two bytes as one 16-bit offset (`offset1:offset0`).

use super::Site;
use super::operand::vgpr;
use crate::constants::gfx10::FIELD_SHARED;
use crate::formats::operand::{bits, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Control, Encoding, Instruction};

const GLOBAL_SHARE: u32 = 17;
/// Bit 16 of the first dword, which no gfx10 DS form sets.
const RESERVED: u32 = 0x0001_0000;

/// The destination when the operation returns data, then the address, the first and the
/// second data register, each where the operation reads one.
pub(super) fn decode(reader: &mut Reader<'_>, site: Site, word: u32) -> Result<Instruction, Error> {
    let second = reader.word()?;
    let opcode = bits(word, 18, 8);
    let operation = site.operation(Encoding::Ds, opcode)?;
    let mut instruction = site.instruction(Encoding::Ds, opcode, operation);
    if flag(word, GLOBAL_SHARE) {
        let text = format!("{}: the global data share is not read", operation.mnemonic);
        return Err(site.refuse(FIELD_SHARED, text));
    }
    site.clear(word, RESERVED, "DS")?;
    if operation.output > 0 {
        instruction.destination = Some(vgpr(site, second, 24, operation.output)?);
    }
    for (field, width) in operation.inputs.iter().enumerate() {
        if *width > 0 {
            let shift = 8 * field as u32;
            instruction.sources.push(vgpr(site, second, shift, *width)?);
        }
    }
    instruction.control = Control::Immediate(bits(word, 0, 16) as u16);
    Ok(instruction)
}
