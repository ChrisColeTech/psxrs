//! Typed buffer loads (MTBUF): the operation's own record (`translate/gfx10/typed_buffer.rs`),
//! data in the destination, then the address register, the V# and the scalar offset. The
//! record's `data_format` holds the unified format: gfx10 has one 7-bit field where gfx7 has a
//! data and a number format. `glc`, `slc` and `dlc` are cache policy for a load.

use super::{no_rule, own_record};
use crate::constants::gfx10_opcodes::mubuf;
use crate::model::gfx10::{self, Encoding};
use crate::model::{BufferControl, Control, Error, Instruction, Operand};

/// `buffer_load_ubyte`, `_sbyte`, `_ushort` and `_sshort` (MUBUF) read one byte or two at a
/// byte address, zero- or sign-extended (RDNA ISA): a one-channel element of `8_UINT` (5),
/// `8_SINT` (6), `16_UINT` (11) or `16_SINT` (12), the V#'s format not used. They take the
/// typed load's record with that format.
pub(super) fn small_format(opcode: u16) -> Option<u8> {
    Some(match opcode {
        mubuf::BUFFER_LOAD_UBYTE => 5,
        mubuf::BUFFER_LOAD_SBYTE => 6,
        mubuf::BUFFER_LOAD_USHORT => 11,
        mubuf::BUFFER_LOAD_SSHORT => 12,
        _ => return None,
    })
}

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let gfx10::Control::Buffer(mut control) = instruction.control else {
        return Err(no_rule(instruction));
    };
    if instruction.encoding == Encoding::Mubuf {
        control.format = small_format(instruction.opcode).ok_or_else(|| no_rule(instruction))?;
    }
    let mut lowered = own_record(instruction)?;
    // MUBUF lists no address when neither is enabled; the typed record keeps the field, which
    // isn't read then (as an MTBUF field of 0 decodes).
    if !control.offset_enable && !control.index_enable && instruction.encoding == Encoding::Mubuf {
        let [resource, scalar, ..] = lowered.sources;
        lowered.sources = [Operand::Vgpr(0), resource, scalar, Operand::None];
    }
    lowered.control = Control::Buffer(BufferControl {
        offset: control.offset,
        offset_enable: control.offset_enable,
        index_enable: control.index_enable,
        globally_coherent: control.globally_coherent,
        system_coherent: control.system_coherent,
        data_format: control.format,
        ..BufferControl::default()
    });
    Ok(lowered)
}
