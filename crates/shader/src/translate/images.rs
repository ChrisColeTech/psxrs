//! MIMG: samples through a T# and an S#, texel reads through a T#, and texel stores.

#[path = "image_store.rs"]
mod image_store;
#[path = "resource_values.rs"]
mod resource_values;

use super::Translator;
use super::image_address::Cursor;
use super::image_forms::{gather_form, load_has_level, sample_form};
use crate::constants::opcodes::mimg;
use crate::constants::{
    FIELD_FLAGS, FIELD_RESOURCE, IMAGE_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_SHORT_DWORDS,
    IMAGE_TYPE_SHIFT, SAMPLER_DESCRIPTOR_DWORDS,
};
use crate::model::{
    Control, Error, ImageControl, ImageShape, Instruction, Operand, SampleLevel, SampleOp, ValueId,
    ValueKind, ValueType, WordPath,
};

/// A depth compare gives one number, in channel 0.
const COMPARE_CHANNELS: u8 = 0b0001;
/// A layer is the third coordinate (`image_store.rs` too).
const LAYER_COORDINATE: u8 = 2;

impl Translator<'_> {
    /// The shape of the T# at `location`, from its type field. A cube is addressed as an
    /// array of its faces; the programs do that without setting `da`, so the flag is not
    /// asked. Without a draw call (`assume_2d_images`) there is no type: an image is taken
    /// to be 2D unless the instruction addresses layers (`layered`).
    fn image_shape(
        &self,
        instruction: &Instruction,
        location: &WordPath,
        layered: bool,
    ) -> Result<ImageShape, Error> {
        let registers = &self.binary.registers;
        let supplied = registers.words(location, IMAGE_DESCRIPTOR_SHORT_DWORDS);
        let kind = supplied.map(|words| words[3] >> IMAGE_TYPE_SHIFT);
        if registers.assume_2d_images {
            return Ok([ImageShape::Plane, ImageShape::Layers][usize::from(layered)]);
        }
        let reason = match kind {
            // Type 0 is no image: the T# names a null resource, which the console's image
            // unit reads as zeros. The draw still runs; its sample returns 0.
            Some(0) => return Ok(ImageShape::Plane),
            Some(kind) => match ImageShape::of_type(kind) {
                Some(shape) => return Ok(shape),
                None => format!(
                    "the T# at {location} has type {kind}; translated are 1D (8), 2D (9), 3D \
                     (10), cube (11), 1D array (12) and 2D array (13)"
                ),
            },
            None => format!("the T# at {location} was not supplied, so its image type is unknown"),
        };
        Err(self.error(instruction, FIELD_RESOURCE, reason))
    }

    /// The image an instruction reads, and its shape. `layered` says the instruction
    /// addresses layers, for when no descriptor does.
    pub(super) fn image_resource(
        &mut self,
        instruction: &Instruction,
        control: ImageControl,
        layered: bool,
    ) -> Result<(ValueId, ImageShape), Error> {
        let dwords = if control.short_descriptor {
            IMAGE_DESCRIPTOR_SHORT_DWORDS
        } else {
            IMAGE_DESCRIPTOR_DWORDS
        };
        let descriptor = self.descriptor(instruction, instruction.sources[1], dwords)?;
        let shape = self.image_shape(instruction, &descriptor, layered)?;
        let kind = ValueKind::Image {
            descriptor,
            short_descriptor: control.short_descriptor,
            shape,
        };
        Ok((self.resource(ValueType::Image, kind)?, shape))
    }

    /// The enabled channels land in consecutive registers from the data register.
    pub(super) fn write_channels(
        &mut self,
        instruction: &Instruction,
        data_mask: u8,
        vector: ValueId,
    ) -> Result<(), Error> {
        let Operand::Vgpr(mut register) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        for component in 0..4 {
            if data_mask & (1 << component) == 0 {
                continue;
            }
            let value = self.word(ValueKind::Extract { vector, component })?;
            self.write(instruction, Operand::Vgpr(register), value)?;
            register = register.wrapping_add(1);
        }
        Ok(())
    }

    /// A texel store (`image_store`, `image_store_mip`): see `image_store.rs`.
    pub(super) fn image(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (Control::Image(control), Operand::Vgpr(address)) =
            (instruction.control, instruction.sources[0])
        else {
            return Err(self.untranslated(instruction));
        };
        let opcode = instruction.opcode;
        if opcode == mimg::IMAGE_GET_RESINFO {
            return self.image_info(instruction, control, address);
        }
        if matches!(opcode, mimg::IMAGE_STORE | mimg::IMAGE_STORE_MIP) {
            return self.store_image(instruction, control, address, opcode);
        }
        let gather = sample_form(opcode)
            .is_none()
            .then(|| gather_form(opcode))
            .flatten();
        let (form, level) = (sample_form(opcode).or(gather), load_has_level(opcode));
        if form.is_none() && level.is_none() {
            return Err(self.untranslated(instruction));
        }
        // gfx10 has the rule; gfx7's titles weren't run with it.
        if form.is_some_and(|form| form.clamp) {
            let reason = "a sample that clamps its level (_cl) has no gfx7 rule";
            return Err(self.error(instruction, FIELD_FLAGS, reason));
        }
        // A texel read is addressed in texels whatever `unorm` says; a sample is not.
        if control.texture_fail || (control.unnormalized && form.is_some()) {
            let reason = "unorm on a sample and tfe are not translated";
            return Err(self.error(instruction, FIELD_FLAGS, reason));
        }
        // A 2D, array or cube sample has two derivatives each way.
        let before = form.map_or(0, |form| form.before_coordinates(2));
        // The register a layer would be in: a cube face number there says the image is one.
        let face = address.wrapping_add(before).wrapping_add(LAYER_COORDINATE);
        let layered = control.declare_array || self.holds_face(face);
        let (image, shape) = self.image_resource(instruction, control, layered)?;
        let mut cursor = Cursor::at(address);
        let op = match gather {
            Some(form) => self.gather_op(instruction, form, shape, control.data_mask)?,
            None => SampleOp::Filter,
        };
        let kind = if let Some(form) = form {
            if form.compare && op == SampleOp::Filter && control.data_mask != COMPARE_CHANNELS {
                let reason = "a depth compare gives channel 0 only, and dmask asks for others";
                return Err(self.error(instruction, FIELD_FLAGS, reason));
            }
            let descriptor = self.descriptor(
                instruction,
                instruction.sources[2],
                SAMPLER_DESCRIPTOR_DWORDS,
            )?;
            let sampler = self.resource(ValueType::Sampler, ValueKind::Sampler { descriptor })?;
            let address = self.sample_address(instruction, &mut cursor, form, shape)?;
            ValueKind::Sample {
                op,
                image,
                sampler,
                coordinates: address.coordinates,
                level: address.level,
                compare: address.compare,
                offset: address.offset,
                clamp: address.clamp,
            }
        } else {
            let coordinates = self.take(instruction, &mut cursor, shape.coordinates())?;
            let lod = match level {
                Some(true) => self.take(instruction, &mut cursor, 1)?.pop(),
                _ => None,
            };
            ValueKind::Texel {
                image,
                coordinates,
                lod,
            }
        };
        // A read at a given level needs no neighbour's coordinates, so it may run where its
        // lane does alone (`guarded_read`).
        let vector = match &kind {
            ValueKind::Sample { op, level, .. }
                if *op != SampleOp::Lod
                    && !matches!(level, SampleLevel::Implicit | SampleLevel::Bias(_)) =>
            {
                self.guarded_read(ValueType::Vector4, kind)?
            }
            _ => self.program.add_value(ValueType::Vector4, kind)?,
        };
        let mask = match op {
            SampleOp::Gather(_) => 0b1111,
            _ => control.data_mask,
        };
        self.write_channels(instruction, mask, vector)
    }
}
