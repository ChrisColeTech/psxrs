use super::operation;
use crate::constants::gfx10::{FIELD_DIMENSION, FIELD_IMAGE_FLAGS};
use crate::constants::gfx10_opcodes::mimg;
use crate::constants::{IMAGE_DESCRIPTOR_DWORDS, IMAGE_TYPE_2D, IMAGE_TYPE_3D, IMAGE_TYPE_SHIFT};
use crate::model::{
    Error, ImageShape, Instruction, Operand, Operation, SampleLevel, ShapedImage, ValueId,
    ValueKind, ValueType, WordPath,
};

/// A data mask with every channel.
const ALL_CHANNELS: u8 = 0xf;
use crate::translate::Translator;

impl Translator<'_> {
    /// The instruction says which shape it addresses. A T# the draw supplied must agree: what
    /// the hardware reads from one that does not was not checked.
    fn check_shape(
        &self,
        instruction: &Instruction,
        location: &WordPath,
        shape: ImageShape,
    ) -> Result<(), Error> {
        let registers = &self.binary.registers;
        let supplied = registers.words(location, IMAGE_DESCRIPTOR_DWORDS);
        let Some(words) = supplied.filter(|_| !registers.assume_2d_images) else {
            return Ok(());
        };
        let found = words[3] >> IMAGE_TYPE_SHIFT;
        let expected = match shape {
            ImageShape::Plane => IMAGE_TYPE_2D,
            ImageShape::Volume => IMAGE_TYPE_3D,
            ImageShape::Layers => {
                return Err(self.error(instruction, FIELD_DIMENSION, "layers have no rule"));
            }
        };
        if found == expected {
            return Ok(());
        }
        let reason = format!("the T# at {location} has type {found}, not {expected}");
        Err(self.error(instruction, FIELD_DIMENSION, reason))
    }

    /// `image_sample` and `image_load`. Their descriptors are the first sources.
    pub(super) fn shaped_image(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
    ) -> Result<(), Error> {
        let shape = control.shape;
        let [resource, sampler, ..] = instruction.sources;
        let descriptor = self.descriptor(instruction, resource, IMAGE_DESCRIPTOR_DWORDS)?;
        self.check_shape(instruction, &descriptor, shape)?;
        let kind = ValueKind::Image {
            descriptor,
            short_descriptor: false,
            shape,
        };
        let image = self.resource(ValueType::Image, kind)?;
        let mut coordinates = Vec::with_capacity(shape.coordinates());
        for register in control.coordinates.into_iter().take(shape.coordinates()) {
            coordinates.push(self.read(instruction, Operand::Vgpr(register))?);
        }
        if operation(instruction) == Some(("mimg", mimg::IMAGE_STORE)) {
            return self.store_texel(instruction, control, image, coordinates);
        }
        let kind = match operation(instruction) {
            // `image_sample_a` reads its S# as `image_sample` does (`lower/image.rs`).
            Some(("mimg", mimg::IMAGE_SAMPLE | mimg::IMAGE_SAMPLE_A)) => ValueKind::Sample {
                image,
                sampler: self.any_sampler(instruction, sampler)?,
                coordinates,
                level: SampleLevel::Implicit,
                compare: None,
                offset: None,
            },
            Some(("mimg", mimg::IMAGE_LOAD)) => ValueKind::Texel {
                image,
                coordinates,
                lod: None,
            },
            _ => return Err(self.untranslated(instruction)),
        };
        let vector = self.program.add_value(ValueType::Vector4, kind)?;
        self.write_channels(instruction, control.data_mask, vector)
    }

    /// `image_store` of all four channels from the data registers, in order. Another mask
    /// would write some channels of a texel and keep the rest, which a storage image write
    /// can't do: it is refused by name.
    fn store_texel(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        image: ValueId,
        coordinates: Vec<ValueId>,
    ) -> Result<(), Error> {
        if control.data_mask != ALL_CHANNELS {
            let reason = format!("a store of channels {:#x} has no rule", control.data_mask);
            return Err(self.error(instruction, FIELD_IMAGE_FLAGS, reason));
        }
        let Operand::Vgpr(first) = instruction.sources[1] else {
            return Err(self.untranslated(instruction));
        };
        let mut values = [image; 4];
        for (offset, value) in (0..).zip(values.iter_mut()) {
            let register = first
                .checked_add(offset)
                .ok_or_else(|| self.untranslated(instruction))?;
            *value = self.read(instruction, Operand::Vgpr(register))?;
        }
        self.check_effect(instruction)?;
        let lane = self.lane()?;
        let guard = (self.known(lane) != Some(true)).then_some(lane);
        self.program.block.push(Operation::StoreTexel {
            image,
            coordinates,
            values,
            guard,
        });
        Ok(())
    }
}
