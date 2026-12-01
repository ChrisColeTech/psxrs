//! gfx10 instructions as the canonical (gfx7) records the translator takes. Only the three
//! instructions of the first slice (docs/waves/X3.md) are lowered: each was checked to mean
//! the same on both generations. An opcode gets here by a rule, never by its name.

use crate::constants::gfx10::{FIELD_LOWERING, NOT_LOWERED};
use crate::constants::gfx10_opcodes as native;
use crate::constants::opcodes::{mubuf, sopp, vop};
use crate::model::gfx10::{self, Encoding, Register};
use crate::model::{BufferControl, Class, Control, Error, Generation, Instruction, Operand};

fn operand(operand: gfx10::Operand) -> Option<Operand> {
    if operand.absolute || operand.negate {
        return None;
    }
    match operand.register {
        Register::Sgpr(number) => Some(Operand::Sgpr(number)),
        Register::Vgpr(number) => Some(Operand::Vgpr(number)),
        Register::Integer(value) => Some(Operand::Constant(i32::from(value).cast_unsigned())),
        _ => None,
    }
}

fn rule(instruction: &gfx10::Instruction) -> Option<Instruction> {
    let mut lowered = Instruction {
        offset: instruction.offset,
        dwords: instruction.dwords,
        class: Class::Sopp,
        opcode: sopp::S_ENDPGM,
        destination: Operand::None,
        sources: [Operand::None; 4],
        control: Control::None,
    };
    let key = (
        instruction.encoding,
        instruction.opcode,
        instruction.control,
    );
    match key {
        (Encoding::Sopp, native::sopp::S_ENDPGM, gfx10::Control::Immediate(value)) => {
            lowered.control = Control::Immediate(value);
        }
        (Encoding::Vop2, native::vop2::V_LSHLREV_B32, gfx10::Control::None) => {
            (lowered.class, lowered.opcode) = (Class::Vop, vop::V_LSHLREV_B32);
            lowered.destination = operand(instruction.destination?)?;
            let [amount, value] = instruction.sources.as_slice() else {
                return None;
            };
            lowered.sources[0] = operand(*amount)?;
            lowered.sources[1] = operand(*value)?;
        }
        (Encoding::Mubuf, native::mubuf::BUFFER_STORE_DWORD, gfx10::Control::Buffer(control))
            if !control.device_coherent =>
        {
            (lowered.class, lowered.opcode) = (Class::Mubuf, mubuf::BUFFER_STORE_DWORD);
            let [data, address, resource, offset] = instruction.sources.as_slice() else {
                return None;
            };
            lowered.destination = operand(*data)?;
            lowered.sources[0] = operand(*address)?;
            lowered.sources[1] = operand(*resource)?;
            lowered.sources[2] = operand(*offset)?;
            lowered.control = Control::Buffer(BufferControl {
                offset: control.offset,
                offset_enable: control.offset_enable,
                index_enable: control.index_enable,
                globally_coherent: control.globally_coherent,
                system_coherent: control.system_coherent,
                ..BufferControl::default()
            });
        }
        _ => return None,
    }
    Some(lowered)
}

/// Lowers one instruction, or refuses it by mnemonic.
pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    rule(instruction).ok_or_else(|| {
        let text = format!("{}: {NOT_LOWERED}", instruction.mnemonic());
        Error::decode(Generation::Gfx10, instruction.offset, FIELD_LOWERING, text)
    })
}
