use super::{no_rule, own_record, record, refuse};
use crate::constants::gfx10::FIELD_BUFFER_FLAGS;
use crate::constants::gfx10_opcodes::{mubuf as own_mubuf, smem};
use crate::constants::opcodes::{mubuf, smrd};
use crate::constants::{DWORD_BYTES, FIELD_OPERAND};
use crate::model::gfx10::{self, Encoding, Register};
use crate::model::{BufferControl, Class, Control, Error, Instruction, Operand};

/// Scalar loads. The number of dwords and the pointer or V# they read are as on gfx7.
const LOADS: [(u16, u16); 9] = [
    (smem::S_LOAD_DWORD, smrd::S_LOAD_DWORD),
    (smem::S_LOAD_DWORDX2, smrd::S_LOAD_DWORDX2),
    (smem::S_LOAD_DWORDX4, smrd::S_LOAD_DWORDX4),
    (smem::S_LOAD_DWORDX16, smrd::S_LOAD_DWORDX16),
    (smem::S_BUFFER_LOAD_DWORD, smrd::S_BUFFER_LOAD_DWORD),
    (smem::S_BUFFER_LOAD_DWORDX2, smrd::S_BUFFER_LOAD_DWORDX2),
    (smem::S_BUFFER_LOAD_DWORDX4, smrd::S_BUFFER_LOAD_DWORDX4),
    (smem::S_BUFFER_LOAD_DWORDX8, smrd::S_BUFFER_LOAD_DWORDX8),
    (smem::S_BUFFER_LOAD_DWORDX16, smrd::S_BUFFER_LOAD_DWORDX16),
];

/// The offset. gfx10 adds a signed constant and a register, both in **bytes**; the record
/// holds either a constant in dwords, as gfx7 encodes it, or a register of bytes.
fn offset(instruction: &gfx10::Instruction, bytes: i32) -> Result<Operand, Error> {
    let register = instruction
        .sources
        .get(1)
        .copied()
        .ok_or_else(|| no_rule(instruction))?;
    if register.register != Register::Null {
        if bytes != 0 {
            let reason = "a register and a constant offset together have no rule";
            return Err(refuse(instruction, FIELD_OPERAND, reason));
        }
        return Ok(super::operands::source(register));
    }
    let dword_bytes = DWORD_BYTES as u32;
    match u32::try_from(bytes) {
        Ok(bytes) if bytes.is_multiple_of(dword_bytes) => {
            Ok(Operand::Constant(bytes / dword_bytes))
        }
        _ => {
            let reason = format!("a constant offset of {bytes} bytes has no rule");
            Err(refuse(instruction, FIELD_OPERAND, reason))
        }
    }
}

/// Buffer accesses with a rule of their own.
const ACCESSES: [u16; 10] = [
    own_mubuf::BUFFER_LOAD_FORMAT_X,
    own_mubuf::BUFFER_LOAD_FORMAT_XY,
    own_mubuf::BUFFER_LOAD_FORMAT_XYZ,
    own_mubuf::BUFFER_LOAD_FORMAT_XYZW,
    own_mubuf::BUFFER_STORE_FORMAT_X,
    own_mubuf::BUFFER_STORE_FORMAT_XY,
    own_mubuf::BUFFER_STORE_FORMAT_XYZW,
    own_mubuf::BUFFER_LOAD_DWORD,
    own_mubuf::BUFFER_LOAD_DWORDX4,
    own_mubuf::BUFFER_STORE_DWORDX4,
];

/// The record's destination is the data register, also for a store. Its sources are the
/// address register (none without an index and an offset), the V# and the scalar offset. The
/// translator reads the format from the V# the draw or dispatch works out.
fn access(
    instruction: &gfx10::Instruction,
    control: gfx10::BufferControl,
) -> Result<Instruction, Error> {
    if control.globally_coherent || control.device_coherent || control.system_coherent {
        let reason = "glc, dlc and slc have no rule";
        return Err(refuse(instruction, FIELD_BUFFER_FLAGS, reason));
    }
    let mut lowered = own_record(instruction)?;
    if lowered.destination == Operand::None {
        let [data, rest @ ..] = lowered.sources;
        lowered.destination = data;
        lowered.sources = [rest[0], rest[1], rest[2], Operand::None];
    }
    if !control.index_enable && !control.offset_enable {
        let [resource, scalar, ..] = lowered.sources;
        lowered.sources = [Operand::None, resource, scalar, Operand::None];
    }
    lowered.control = Control::Buffer(BufferControl {
        offset: control.offset,
        offset_enable: control.offset_enable,
        index_enable: control.index_enable,
        ..BufferControl::default()
    });
    Ok(lowered)
}

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    match (
        instruction.encoding,
        instruction.opcode,
        instruction.control,
    ) {
        (
            Encoding::Smem,
            opcode,
            gfx10::Control::ScalarMemory {
                offset: bytes,
                globally_coherent: false,
                device_coherent: false,
            },
        ) => {
            let (_, opcode) = LOADS
                .iter()
                .find(|row| row.0 == opcode)
                .ok_or_else(|| no_rule(instruction))?;
            let mut lowered = record(instruction, Class::Smrd, *opcode)?;
            lowered.sources[1] = offset(instruction, bytes)?;
            Ok(lowered)
        }
        // The store of the first slice (docs/waves/X3.md).
        (
            Encoding::Mubuf,
            own_mubuf::BUFFER_STORE_DWORD,
            gfx10::Control::Buffer(
                control @ gfx10::BufferControl {
                    device_coherent: false,
                    ..
                },
            ),
        ) if control.offset_enable || control.index_enable => {
            let mut lowered = record(instruction, Class::Mubuf, mubuf::BUFFER_STORE_DWORD)?;
            // gfx7 records keep the data apart from the address, resource and offset.
            let [data, address, resource, scalar] = lowered.sources;
            lowered.destination = data;
            lowered.sources = [address, resource, scalar, Operand::None];
            lowered.control = Control::Buffer(BufferControl {
                offset: control.offset,
                offset_enable: control.offset_enable,
                index_enable: control.index_enable,
                globally_coherent: control.globally_coherent,
                system_coherent: control.system_coherent,
                ..BufferControl::default()
            });
            Ok(lowered)
        }
        (Encoding::Mubuf, opcode, gfx10::Control::Buffer(control))
            if ACCESSES.contains(&opcode) =>
        {
            access(instruction, control)
        }
        (Encoding::Smem, ..) => {
            let reason = "glc and dlc have no rule";
            Err(refuse(instruction, FIELD_BUFFER_FLAGS, reason))
        }
        _ => Err(no_rule(instruction)),
    }
}
