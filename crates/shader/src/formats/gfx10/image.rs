use super::Site;
use super::memory::DESCRIPTOR_STRIDE;
use super::operand::{fixed, vgpr};
use crate::constants::gfx10::{FIELD_ADDRESS, FIELD_DIMENSION, FIELD_IMAGE_FLAGS};
use crate::formats::operand::{bits, byte, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{
    Control, Dimension, Encoding, ImageControl, Instruction, image_addresses,
};

/// First dword: a 128-bit T#, texture-fail and LOD warnings (bits 15 to 17). Each changes the
/// operands, and no program here sets one.
const UNREAD_FLAGS: u32 = 0x0003_8000;
/// Second dword: 16-bit addresses (bit 62 of the instruction).
const HALF_ADDRESSES: u32 = 0x4000_0000;
/// Second dword: 16-bit data (bit 63).
const HALF_DATA: u32 = 0x8000_0000;
/// First dword bits 6 and 14, and second dword bits 26 to 29.
const RESERVED: u32 = 0x0000_4040;
const RESERVED_SECOND: u32 = 0x3c00_0000;
const ADDRESSES_PER_DWORD: u8 = 4;
/// A gather gives four texels' channel, whatever its data mask.
const GATHERED: u8 = 4;

fn dimension(site: Site, word: u32) -> Result<Dimension, Error> {
    Ok(match bits(word, 3, 3) {
        0 => Dimension::D1,
        1 => Dimension::D2,
        2 => Dimension::D3,
        3 => Dimension::Cube,
        4 => Dimension::D1Array,
        5 => Dimension::D2Array,
        6 => Dimension::D2Msaa,
        7 => Dimension::D2MsaaArray,
        other => return Err(site.refuse(FIELD_DIMENSION, format!("{other} is not read"))),
    })
}

/// The address operands: one range, or in the non-sequential (NSA) form the first register
/// and one to three more dwords holding a register number per byte for the rest.
fn addresses(
    reader: &mut Reader<'_>,
    site: Site,
    instruction: &mut Instruction,
    (word, second, count): (u32, u32, u8),
) -> Result<u8, Error> {
    let extra = byte(word, 1, 2);
    if extra == 0 {
        instruction.sources.push(vgpr(site, second, 0, count)?);
        return Ok(1);
    }
    if count < 2 || (count - 1).div_ceil(ADDRESSES_PER_DWORD) != extra {
        let text = format!("{extra} address dwords do not fit {count} addresses");
        return Err(site.refuse(FIELD_ADDRESS, text));
    }
    instruction.sources.push(vgpr(site, second, 0, 1)?);
    let mut left = u32::from(count - 1);
    for _ in 0..extra {
        let registers = reader.word()?;
        let used = left.min(u32::from(ADDRESSES_PER_DWORD));
        for field in 0..used {
            instruction
                .sources
                .push(vgpr(site, registers, 8 * field, 1)?);
        }
        if used < u32::from(ADDRESSES_PER_DWORD) {
            site.clear(registers, u32::MAX << (8 * used), "MIMG address dword")?;
        }
        left -= used;
    }
    Ok(count)
}

/// MIMG: two dwords, and in the non-sequential address (NSA) form one to three more.
pub(super) fn decode(reader: &mut Reader<'_>, site: Site, word: u32) -> Result<Instruction, Error> {
    let opcode = bits(word, 18, 7) | bits(word, 0, 1) << 7;
    let operation = site.operation(Encoding::Mimg, opcode)?;
    let mut instruction = site.instruction(Encoding::Mimg, opcode, operation);
    let second = reader.word()?;
    if word & UNREAD_FLAGS != 0 {
        let text = format!("{}: r128, tfe and lwe are not read", operation.mnemonic);
        return Err(site.refuse(FIELD_IMAGE_FLAGS, text));
    }
    let half_addresses = second & HALF_ADDRESSES != 0;
    site.clear(word, RESERVED, "MIMG")?;
    site.clear(second, RESERVED_SECOND, "MIMG")?;
    let dimension = dimension(site, word)?;
    let data_mask = byte(word, 8, 4);
    if data_mask == 0 {
        return Err(site.refuse(FIELD_IMAGE_FLAGS, "an empty data mask is not read"));
    }
    let half_data = second & HALF_DATA != 0;
    let gathers = operation.mnemonic.starts_with("image_gather4");
    let channels = if gathers {
        GATHERED
    } else {
        data_mask.count_ones() as u8
    };
    let registers = if half_data {
        channels.div_ceil(2)
    } else {
        channels
    };
    let data = vgpr(site, second, 8, registers)?;
    if operation.has('w') {
        instruction.sources.push(data);
    } else {
        instruction.destination = Some(data);
    }
    let Some(count) = image_addresses(operation.number, dimension, half_addresses) else {
        let sizes = if half_addresses { " 16-bit" } else { "" };
        let text = format!("{}: the{sizes} addresses are not known", operation.mnemonic);
        return Err(site.refuse(FIELD_ADDRESS, text));
    };
    let operands = addresses(reader, site, &mut instruction, (word, second, count))?;
    let [resource, sampler, _] = operation.inputs;
    let number = bits(second, 16, 5) * DESCRIPTOR_STRIDE;
    instruction.sources.push(fixed(site, number, resource)?);
    let number = bits(second, 21, 5) * DESCRIPTOR_STRIDE;
    if sampler > 0 {
        instruction.sources.push(fixed(site, number, sampler)?);
    } else if number != 0 {
        let text = format!("{} has no sampler", operation.mnemonic);
        return Err(site.refuse(FIELD_IMAGE_FLAGS, text));
    }
    instruction.control = Control::Image(ImageControl {
        dimension,
        data_mask,
        addresses: operands,
        address_count: count,
        half_data,
        half_addresses,
        non_sequential: byte(word, 1, 2) != 0,
        unnormalized: flag(word, 12),
        globally_coherent: flag(word, 13),
        device_coherent: flag(word, 7),
        system_coherent: flag(word, 25),
    });
    Ok(instruction)
}
