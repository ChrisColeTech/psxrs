use super::Site;
use super::memory::DESCRIPTOR_STRIDE;
use super::operand::{fixed, vgpr};
use crate::constants::gfx10::{FIELD_ADDRESS, FIELD_DIMENSION, FIELD_IMAGE_FLAGS};
use crate::formats::operand::{bits, byte, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Control, Dimension, Encoding, ImageControl, Instruction};

/// First dword: a 128-bit T#, texture-fail and LOD warnings (bits 15 to 17). Each changes the
/// operands, and no program here sets one.
const UNREAD_FLAGS: u32 = 0x0003_8000;
/// Second dword: 16-bit addresses and 16-bit data (bits 62 and 63 of the instruction).
const UNREAD_HALVES: u32 = 0xc000_0000;
/// First dword bits 6 and 14, and second dword bits 26 to 29.
const RESERVED: u32 = 0x0000_4040;
const RESERVED_SECOND: u32 = 0x3c00_0000;
const ADDRESSES_PER_DWORD: u8 = 4;

/// MIMG: two dwords, and in the non-sequential address (NSA) form one to three more, which
/// hold a register number per byte for the addresses after the first.
pub(super) fn decode(reader: &mut Reader<'_>, site: Site, word: u32) -> Result<Instruction, Error> {
    let opcode = bits(word, 18, 7) | bits(word, 0, 1) << 7;
    let operation = site.operation(Encoding::Mimg, opcode)?;
    let mut instruction = site.instruction(Encoding::Mimg, opcode, operation);
    let second = reader.word()?;
    if word & UNREAD_FLAGS != 0 || second & UNREAD_HALVES != 0 {
        let text = format!("{}: r128, tfe, lwe, a16, d16", operation.mnemonic);
        return Err(site.refuse(FIELD_IMAGE_FLAGS, format!("{text} are not read")));
    }
    site.clear(word, RESERVED, "MIMG")?;
    site.clear(second, RESERVED_SECOND, "MIMG")?;
    let dimension = match bits(word, 3, 3) {
        0 => Dimension::D1,
        1 => Dimension::D2,
        2 => Dimension::D3,
        4 => Dimension::D1Array,
        5 => Dimension::D2Array,
        7 => Dimension::D2MsaaArray,
        other => {
            let name = if other == 3 { "cube" } else { "2D MSAA" };
            return Err(site.refuse(FIELD_DIMENSION, format!("{name} ({other}) is not read")));
        }
    };
    let data_mask = byte(word, 8, 4);
    if data_mask == 0 {
        return Err(site.refuse(FIELD_IMAGE_FLAGS, "an empty data mask is not read"));
    }
    let data = vgpr(site, second, 8, data_mask.count_ones() as u8)?;
    if operation.has('w') {
        instruction.sources.push(data);
    } else {
        instruction.destination = Some(data);
    }
    let coordinates = dimension.coordinates();
    let extra = byte(word, 1, 2);
    if extra == 0 {
        instruction
            .sources
            .push(vgpr(site, second, 0, coordinates)?);
    } else {
        if (coordinates - 1).div_ceil(ADDRESSES_PER_DWORD) != extra {
            let text = format!("{extra} address dwords do not fit {coordinates} coordinates");
            return Err(site.refuse(FIELD_ADDRESS, text));
        }
        instruction.sources.push(vgpr(site, second, 0, 1)?);
        // Every form here has at most four coordinates, so one dword holds the other three.
        let registers = reader.word()?;
        for field in 0..u32::from(coordinates - 1) {
            instruction
                .sources
                .push(vgpr(site, registers, 8 * field, 1)?);
        }
        let used = 8 * u32::from(coordinates - 1);
        site.clear(registers, u32::MAX << used, "MIMG address dword")?;
    }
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
        addresses: if extra == 0 { 1 } else { coordinates },
        non_sequential: extra != 0,
        unnormalized: flag(word, 12),
        globally_coherent: flag(word, 13),
        device_coherent: flag(word, 7),
        system_coherent: flag(word, 25),
    });
    Ok(instruction)
}
