use super::operation;
use crate::constants::gfx10::FIELD_DIMENSION;
use crate::constants::gfx10_opcodes::mimg;
use crate::constants::{
    IMAGE_DESCRIPTOR_DWORDS, IMAGE_TYPE_2D, IMAGE_TYPE_3D, IMAGE_TYPE_SHIFT,
    SAMPLER_DESCRIPTOR_DWORDS,
};
use crate::model::{
    Error, ImageShape, Instruction, Operand, SampleLevel, ShapedImage, ValueKind, ValueType,
    WordPath,
};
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
        let kind = match operation(instruction) {
            Some(("mimg", mimg::IMAGE_SAMPLE)) => {
                let descriptor =
                    self.descriptor(instruction, sampler, SAMPLER_DESCRIPTOR_DWORDS)?;
                let kind = ValueKind::Sampler { descriptor };
                ValueKind::Sample {
                    image,
                    sampler: self.resource(ValueType::Sampler, kind)?,
                    coordinates,
                    level: SampleLevel::Implicit,
                    compare: None,
                    offset: None,
                }
            }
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
}
