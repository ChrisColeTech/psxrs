use super::Translator;
use crate::constants::opcodes::{mimg, mubuf};
use crate::constants::{
    BUFFER_DESCRIPTOR_DWORDS, FIELD_FLAGS, FIELD_RESOURCE, IMAGE_DESCRIPTOR_DWORDS,
    IMAGE_DESCRIPTOR_SHORT_DWORDS, SAMPLER_DESCRIPTOR_DWORDS,
};
use crate::model::{
    BinaryOp, Control, Error, Instruction, Operand, Operation, ValueKind, ValueType,
};

impl Translator<'_> {
    /// The user-data position of the descriptor in `operand`, or an error naming what was there.
    fn descriptor(
        &self,
        instruction: &Instruction,
        operand: Operand,
        dwords: usize,
    ) -> Result<u8, Error> {
        self.user_data(operand, dwords).ok_or_else(|| {
            let reason = format!("{operand:?} does not hold {dwords} untouched user-data words");
            self.error(instruction, FIELD_RESOURCE, reason)
        })
    }

    pub(super) fn buffer(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Control::Buffer(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        if instruction.opcode != mubuf::BUFFER_STORE_DWORD {
            return Err(self.untranslated(instruction));
        }
        if control.index_enable || control.address64 || control.texture_fail {
            let reason = "idxen, addr64 and tfe are not translated";
            return Err(self.error(instruction, FIELD_FLAGS, reason));
        }
        let sgpr_base = self.descriptor(
            instruction,
            instruction.sources[1],
            BUFFER_DESCRIPTOR_DWORDS,
        )?;
        let resource = self.resource(ValueType::Buffer, ValueKind::UserBuffer { sgpr_base })?;
        // Address = immediate offset + the scalar offset + the VGPR offset when `offen`.
        let mut parts = Vec::new();
        if control.offset_enable {
            parts.push(self.read(instruction, instruction.sources[0])?);
        }
        if instruction.sources[2] != Operand::Constant(0) {
            parts.push(self.read(instruction, instruction.sources[2])?);
        }
        if control.offset != 0 || parts.is_empty() {
            parts.push(self.constant(u32::from(control.offset))?);
        }
        let mut byte_offset = parts[0];
        for part in &parts[1..] {
            byte_offset = self.binary(BinaryOp::Add, byte_offset, *part)?;
        }
        let value = self.read(instruction, instruction.destination)?;
        self.program.block.push(Operation::StoreDword {
            resource,
            byte_offset,
            value,
        });
        Ok(())
    }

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
        let image_base = self.descriptor(instruction, instruction.sources[1], dwords)?;
        let sampler_base = self.descriptor(
            instruction,
            instruction.sources[2],
            SAMPLER_DESCRIPTOR_DWORDS,
        )?;
        let image = self.resource(
            ValueType::Image,
            ValueKind::UserImage {
                sgpr_base: image_base,
                short_descriptor: control.short_descriptor,
            },
        )?;
        let sampler = self.resource(
            ValueType::Sampler,
            ValueKind::UserSampler {
                sgpr_base: sampler_base,
            },
        )?;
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
