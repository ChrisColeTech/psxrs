use super::{no_rule, own_record, record, refuse};
use crate::constants::gfx10::FIELD_BUFFER_FLAGS;
use crate::constants::gfx10_opcodes::{mubuf as own_mubuf, smem};
use crate::constants::opcodes::{mubuf, smrd};
use crate::constants::{DWORD_BYTES, FIELD_OPERAND};
use crate::model::gfx10::{self, Encoding, Register};
use crate::model::{BufferControl, Class, Control, Error, Instruction, Operand};

/// Scalar loads. The number of dwords and the pointer or V# they read are as on gfx7.
const LOADS: [(u16, u16); 10] = [
    (smem::S_LOAD_DWORD, smrd::S_LOAD_DWORD),
    (smem::S_LOAD_DWORDX2, smrd::S_LOAD_DWORDX2),
    (smem::S_LOAD_DWORDX4, smrd::S_LOAD_DWORDX4),
    (smem::S_LOAD_DWORDX8, smrd::S_LOAD_DWORDX8),
    (smem::S_LOAD_DWORDX16, smrd::S_LOAD_DWORDX16),
    (smem::S_BUFFER_LOAD_DWORD, smrd::S_BUFFER_LOAD_DWORD),
    (smem::S_BUFFER_LOAD_DWORDX2, smrd::S_BUFFER_LOAD_DWORDX2),
    (smem::S_BUFFER_LOAD_DWORDX4, smrd::S_BUFFER_LOAD_DWORDX4),
    (smem::S_BUFFER_LOAD_DWORDX8, smrd::S_BUFFER_LOAD_DWORDX8),
    (smem::S_BUFFER_LOAD_DWORDX16, smrd::S_BUFFER_LOAD_DWORDX16),
];

/// Dword loads and stores, and the gfx7 opcode each has. The dwords move as on gfx7.
const DWORDS: [(u16, u16); 8] = [
    (own_mubuf::BUFFER_LOAD_DWORD, mubuf::BUFFER_LOAD_DWORD),
    (own_mubuf::BUFFER_LOAD_DWORDX2, mubuf::BUFFER_LOAD_DWORDX2),
    (own_mubuf::BUFFER_LOAD_DWORDX3, mubuf::BUFFER_LOAD_DWORDX3),
    (own_mubuf::BUFFER_LOAD_DWORDX4, mubuf::BUFFER_LOAD_DWORDX4),
    (own_mubuf::BUFFER_STORE_DWORD, mubuf::BUFFER_STORE_DWORD),
    (own_mubuf::BUFFER_STORE_DWORDX2, mubuf::BUFFER_STORE_DWORDX2),
    (own_mubuf::BUFFER_STORE_DWORDX3, mubuf::BUFFER_STORE_DWORDX3),
    (own_mubuf::BUFFER_STORE_DWORDX4, mubuf::BUFFER_STORE_DWORDX4),
];

/// The offset. gfx10 adds a signed constant and a register, both in **bytes**; the record
/// holds either a constant in dwords, as gfx7 encodes it, or a register of bytes. A load may
/// have both: the constant's bytes (two's complement) are then the record's third source
/// (`translate/descriptors.rs` adds them to the register).
fn offset(instruction: &gfx10::Instruction, bytes: i32) -> Result<(Operand, Operand), Error> {
    let register = instruction
        .sources
        .get(1)
        .copied()
        .ok_or_else(|| no_rule(instruction))?;
    if register.register != Register::Null {
        let constant = match bytes {
            0 => Operand::None,
            _ => Operand::Constant(bytes as u32),
        };
        return Ok((super::operands::source(register), constant));
    }
    let dword_bytes = DWORD_BYTES as u32;
    match u32::try_from(bytes) {
        Ok(bytes) if bytes.is_multiple_of(dword_bytes) => {
            Ok((Operand::Constant(bytes / dword_bytes), Operand::None))
        }
        _ => {
            let reason = format!("a constant offset of {bytes} bytes has no rule");
            Err(refuse(instruction, FIELD_OPERAND, reason))
        }
    }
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
            (lowered.sources[1], lowered.sources[2]) = offset(instruction, bytes)?;
            Ok(lowered)
        }
        // Dword loads and stores through a V# (GTA VI's vertex programs pull their vertices
        // so; its compute programs copy). The opcodes are gfx7's, and so is the record: data
        // in the destination, then the address, the V# and the offset. With neither `idxen`
        // nor `offen` the address register isn't read.
        (
            Encoding::Mubuf,
            opcode,
            gfx10::Control::Buffer(
                control @ gfx10::BufferControl {
                    device_coherent: false,
                    ..
                },
            ),
        ) if DWORDS.iter().any(|row| row.0 == opcode) => {
            let gfx7 = DWORDS.iter().find(|row| row.0 == opcode).map(|row| row.1);
            let opcode = gfx7.ok_or_else(|| no_rule(instruction))?;
            let mut lowered = record(instruction, Class::Mubuf, opcode)?;
            if lowered.destination == Operand::None {
                // A store: gfx10 lists its data first.
                let [data, address, resource, scalar] = lowered.sources;
                lowered.destination = data;
                lowered.sources = [address, resource, scalar, Operand::None];
            }
            // With neither, the decoder lists no address; the record keeps its place, unread.
            if !control.offset_enable && !control.index_enable {
                let [resource, scalar, ..] = lowered.sources;
                lowered.sources = [Operand::Vgpr(0), resource, scalar, Operand::None];
            }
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
        // A formatted store: the record of a dword store, whose format the translator reads
        // from the V# a dispatch supplies (`translate/gfx10/formatted_store.rs`).
        (
            Encoding::Mubuf,
            own_mubuf::BUFFER_STORE_FORMAT_X
            | own_mubuf::BUFFER_STORE_FORMAT_XY
            | own_mubuf::BUFFER_STORE_FORMAT_XYZ
            | own_mubuf::BUFFER_STORE_FORMAT_XYZW,
            gfx10::Control::Buffer(
                control @ gfx10::BufferControl {
                    device_coherent: false,
                    ..
                },
            ),
        ) => {
            let mut lowered = own_record(instruction)?;
            let [data, address, resource, scalar] = lowered.sources;
            lowered.destination = data;
            lowered.sources = [address, resource, scalar, Operand::None];
            // With neither `idxen` nor `offen` the decoder lists no address (GTA VI's
            // `f54c712a`: `buffer_store_format_x v0, off, s[4:7], 0`).
            if !control.offset_enable && !control.index_enable {
                let [resource, scalar, ..] = lowered.sources;
                lowered.sources = [Operand::Vgpr(0), resource, scalar, Operand::None];
            }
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
        // The translator reads the format from the V# the draw works out.
        (
            Encoding::Mubuf,
            own_mubuf::BUFFER_LOAD_FORMAT_X
            | own_mubuf::BUFFER_LOAD_FORMAT_XY
            | own_mubuf::BUFFER_LOAD_FORMAT_XYZ
            | own_mubuf::BUFFER_LOAD_FORMAT_XYZW,
            gfx10::Control::Buffer(control),
        ) => {
            // With neither `idxen` nor `offen` the element is record 0: the decoder lists no
            // address, and the index is the constant 0.
            let neither = !control.index_enable && !control.offset_enable;
            if !(control.index_enable || neither) || control.offset_enable {
                let reason = "only the forms with an index or with no address register have a rule";
                return Err(refuse(instruction, FIELD_BUFFER_FLAGS, reason));
            }
            if control.globally_coherent || control.device_coherent || control.system_coherent {
                let reason = "glc, dlc and slc have no rule";
                return Err(refuse(instruction, FIELD_BUFFER_FLAGS, reason));
            }
            let mut lowered = own_record(instruction)?;
            if neither {
                let [resource, scalar, ..] = lowered.sources;
                lowered.sources = [Operand::Constant(0), resource, scalar, Operand::None];
            }
            lowered.control = Control::Buffer(BufferControl {
                offset: control.offset,
                index_enable: true,
                ..BufferControl::default()
            });
            Ok(lowered)
        }
        (Encoding::Smem, ..) => {
            let reason = "glc and dlc have no rule";
            Err(refuse(instruction, FIELD_BUFFER_FLAGS, reason))
        }
        _ => Err(no_rule(instruction)),
    }
}
