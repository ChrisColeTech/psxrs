//! MIMG: image samples through a T# and an S#.

use super::Translator;
use crate::constants::opcodes::mimg;
use crate::constants::{
    FIELD_FLAGS, IMAGE_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_SHORT_DWORDS, SAMPLER_DESCRIPTOR_DWORDS,
};
use crate::model::{Control, Error, Instruction, Operand, ValueKind, ValueType};

pub(super) fn has_translation(opcode: u16) -> bool {
    opcode == mimg::IMAGE_SAMPLE
}

impl Translator<'_> {
    pub(super) fn image(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Control::Image(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        if instruction.opcode != mimg::IMAGE_SAMPLE {
            return Err(self.untranslated(instruction));
        }
        if control.unnormalized || control.declare_array || control.texture_fail {
            let reason = "unorm, da and tfe are not translated";
            return Err(self.error(instruction, FIELD_FLAGS, reason));
        }
        let dwords = if control.short_descriptor {
            IMAGE_DESCRIPTOR_SHORT_DWORDS
        } else {
            IMAGE_DESCRIPTOR_DWORDS
        };
        let descriptor = self.descriptor(instruction, instruction.sources[1], dwords)?;
        let image = self.resource(
            ValueType::Image,
            ValueKind::Image {
                descriptor,
                short_descriptor: control.short_descriptor,
            },
        )?;
        let descriptor = self.descriptor(
            instruction,
            instruction.sources[2],
            SAMPLER_DESCRIPTOR_DWORDS,
        )?;
        let sampler = self.resource(ValueType::Sampler, ValueKind::Sampler { descriptor })?;
        let (Operand::Vgpr(address), Operand::Vgpr(data)) =
            (instruction.sources[0], instruction.destination)
        else {
            return Err(self.untranslated(instruction));
        };
        let u = self.read(instruction, Operand::Vgpr(address))?;
        let v = self.read(instruction, Operand::Vgpr(address.wrapping_add(1)))?;
        let vector = self.program.add_value(
            ValueType::Vector4,
            ValueKind::Sample {
                image,
                sampler,
                coordinates: [u, v],
            },
        )?;
        // The enabled channels land in consecutive registers from the data register.
        let mut register = data;
        for component in 0..4 {
            if control.data_mask & (1 << component) == 0 {
                continue;
            }
            let value = self.word(ValueKind::Extract { vector, component })?;
            self.write(instruction, Operand::Vgpr(register), value)?;
            register = register.wrapping_add(1);
        }
        Ok(())
    }
}
