use super::Site;
use super::operand::{fixed, vgpr};
use crate::constants::FIELD_EXPORT;
use crate::constants::gfx10::{
    EXPORT_COLOR_LAST, EXPORT_DEPTH, EXPORT_NULL, EXPORT_PARAMETER_FIRST, EXPORT_PARAMETER_LAST,
    EXPORT_POSITION_FIRST, EXPORT_POSITION_LAST, EXPORT_PRIMITIVE, FIELD_BUFFER_FLAGS,
};
use crate::formats::operand::{bits, byte, flag};
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{BufferControl, Control, Encoding, ExportTarget, Instruction};

/// Descriptor fields count groups of four scalar registers.
pub(super) const DESCRIPTOR_STRIDE: u32 = 4;
const BUFFER_LOCAL_MEMORY: u32 = 16;
const BUFFER_TEXTURE_FAIL: u32 = 23;
const BUFFER_RESERVED: u32 = 0x0020_0000;
const MTBUF_OPCODE_HIGH: u32 = 21;
const EXPORT_RESERVED: u32 = 0x03ff_e000;

/// MUBUF, MTBUF and EXP: two dwords.
pub(super) fn decode(
    reader: &mut Reader<'_>,
    site: Site,
    encoding: Encoding,
    word: u32,
) -> Result<Instruction, Error> {
    let second = reader.word()?;
    if encoding == Encoding::Exp {
        return export(site, word, second);
    }
    // MTBUF's opcode is bits 16-18 with bit 21 of the second dword above them, and its
    // format bits 19-25 (LLVM `MTBUF_Real_gfx10`); MUBUF has `lds` at bit 16 and keeps bit 21
    // clear.
    let typed = encoding == Encoding::Mtbuf;
    let opcode = match typed {
        true => bits(word, 16, 3) | bits(second, MTBUF_OPCODE_HIGH, 1) << 3,
        false => bits(word, 18, 8),
    };
    let operation = site.operation(encoding, opcode)?;
    let mut instruction = site.instruction(encoding, opcode, operation);
    if (!typed && flag(word, BUFFER_LOCAL_MEMORY)) || flag(second, BUFFER_TEXTURE_FAIL) {
        let text = format!("{}: lds and tfe are not read", operation.mnemonic);
        return Err(site.refuse(FIELD_BUFFER_FLAGS, text));
    }
    if !typed {
        site.clear(second, BUFFER_RESERVED, "MUBUF")?;
    }
    let control = BufferControl {
        format: if typed { byte(word, 19, 7) } else { 0 },
        offset: bits(word, 0, 12) as u16,
        offset_enable: flag(word, 12),
        index_enable: flag(word, 13),
        globally_coherent: flag(word, 14),
        device_coherent: flag(word, 15),
        system_coherent: flag(second, 22),
    };
    let data = vgpr(site, second, 8, operation.output)?;
    if operation.has('w') {
        instruction.sources.push(data);
    } else {
        instruction.destination = Some(data);
    }
    // The index comes first when both are enabled; with neither there is no address (a typed
    // load keeps the field, unread, so its sources are always in the same places).
    let address = u8::from(control.offset_enable) + u8::from(control.index_enable);
    if address > 0 || typed {
        instruction
            .sources
            .push(vgpr(site, second, 0, address.max(1))?);
    }
    let resource = bits(second, 16, 5) * DESCRIPTOR_STRIDE;
    instruction
        .sources
        .push(fixed(site, resource, operation.inputs[0])?);
    instruction
        .sources
        .push(fixed(site, bits(second, 24, 8), 1)?);
    instruction.control = Control::Buffer(control);
    Ok(instruction)
}

fn target(site: Site, number: u8) -> Result<ExportTarget, Error> {
    Ok(match number {
        0..=EXPORT_COLOR_LAST => ExportTarget::Color(number),
        EXPORT_DEPTH => ExportTarget::Depth,
        EXPORT_NULL => ExportTarget::Null,
        EXPORT_POSITION_FIRST..=EXPORT_POSITION_LAST => {
            ExportTarget::Position(number - EXPORT_POSITION_FIRST)
        }
        EXPORT_PRIMITIVE => ExportTarget::Primitive,
        EXPORT_PARAMETER_FIRST..=EXPORT_PARAMETER_LAST => {
            ExportTarget::Parameter(number - EXPORT_PARAMETER_FIRST)
        }
        other => return Err(site.refuse(FIELD_EXPORT, format!("target {other} is not read"))),
    })
}

/// All four register fields are kept; `enable` says which are read. A compressed export reads
/// the first two, each holding two 16-bit values.
fn export(site: Site, word: u32, second: u32) -> Result<Instruction, Error> {
    site.clear(word, EXPORT_RESERVED, "EXP")?;
    let mut instruction = site.instruction(Encoding::Exp, 0, site.operation(Encoding::Exp, 0)?);
    for field in 0..4 {
        instruction.sources.push(vgpr(site, second, 8 * field, 1)?);
    }
    instruction.control = Control::Export {
        target: target(site, byte(word, 4, 6))?,
        enable: byte(word, 0, 4),
        compressed: flag(word, 10),
        done: flag(word, 11),
        valid_mask: flag(word, 12),
    };
    Ok(instruction)
}
