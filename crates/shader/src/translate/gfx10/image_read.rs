//! gfx10 image reads: texel loads, sizes, samples, gathers and level queries.

use crate::constants::gfx10::{FIELD_DIMENSION, FIELD_IMAGE_FLAGS};
use crate::constants::gfx10_opcodes::mimg;
use crate::model::image_form::{LevelSource, gather_form, sample_form, unadjusted};
use crate::model::{
    Error, ImageShape, Instruction, SampleLevel, SampleOp, ShapedImage, ValueId, ValueKind,
    ValueType,
};
use crate::translate::Translator;
use crate::translate::image_address::Cursor;

/// `image_get_resinfo`'s fourth size is the number of levels.
const LEVELS: u8 = 3;
/// `image_get_lod` gives two numbers.
const LOD_CHANNELS: u8 = 0b0011;

impl Translator<'_> {
    /// The channels the data mask enables of a four-channel value.
    fn enabled(&mut self, vector: ValueId, mask: u8) -> Result<Vec<ValueId>, Error> {
        let mut values = Vec::new();
        for component in (0..4).filter(|channel| mask >> channel & 1 != 0) {
            values.push(self.word(ValueKind::Extract { vector, component })?);
        }
        Ok(values)
    }

    pub(super) fn load_texel(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        image: ValueId,
        level: bool,
    ) -> Result<(), Error> {
        let mut cursor = self.addresses(instruction, &control, false)?;
        let coordinates = self.take(instruction, &mut cursor, control.shape.coordinates())?;
        let lod = match level {
            true => Some(self.take_one(instruction, &mut cursor)?),
            false => None,
        };
        let kind = ValueKind::Texel {
            image,
            coordinates,
            lod,
        };
        let vector = self.program.add_value(ValueType::Vector4, kind)?;
        let values = self.enabled(vector, control.data_mask)?;
        self.write_results(instruction, &control, &values)
    }

    /// `image_get_resinfo`: width, height, depth or layers, and levels, as the data mask
    /// enables them. A size past the shape's is 1, as rps5e answers (`ps5gpu/src/shader/
    /// image.rs:1279`); a cube's face count is refused, since rps5e divides the layers by six
    /// there and what the console gives was not measured.
    pub(super) fn image_size(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        image: ValueId,
    ) -> Result<(), Error> {
        if control.half_data {
            return Err(self.error(instruction, FIELD_IMAGE_FLAGS, "d16 has no rule"));
        }
        let mut cursor = Cursor::list(control.addresses());
        let lod = self.take_one(instruction, &mut cursor)?;
        let sizes = control.shape.coordinates() as u8;
        let mut values = Vec::new();
        for component in (0..4).filter(|channel| control.data_mask >> channel & 1 != 0) {
            if control.cube && component == 2 {
                let reason = "the face count of a cube has no rule";
                return Err(self.error(instruction, FIELD_DIMENSION, reason));
            }
            let value = match component {
                LEVELS => self.word(ValueKind::ImageInfo {
                    image,
                    lod,
                    component,
                })?,
                component if component >= sizes => self.constant(1)?,
                component => self.word(ValueKind::ImageInfo {
                    image,
                    lod,
                    component,
                })?,
            };
            values.push(value);
        }
        self.write_results(instruction, &control, &values)
    }

    /// Samples, gathers and `image_get_lod`, through the S# in the second source.
    pub(super) fn sample_image(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        image: ValueId,
        number: u16,
    ) -> Result<(), Error> {
        let adjusted = unadjusted(number) != number;
        let sampler = self.any_sampler(instruction, instruction.sources[1], adjusted)?;
        let mut cursor = self.addresses(instruction, &control, true)?;
        if number == mimg::IMAGE_GET_LOD {
            // The level comes from the coordinates' derivatives; a layer has none.
            let shape = control.shape;
            let mut coordinates = self.take(instruction, &mut cursor, shape.coordinates())?;
            coordinates.truncate(shape.derivatives());
            let vector = self.program.add_value(
                ValueType::Vector4,
                ValueKind::Sample {
                    op: SampleOp::Lod,
                    image,
                    sampler,
                    coordinates,
                    level: SampleLevel::Implicit,
                    compare: None,
                    offset: None,
                    clamp: None,
                },
            )?;
            let values = self.enabled(vector, control.data_mask & LOD_CHANNELS)?;
            return self.write_results(instruction, &control, &values);
        }
        let number = unadjusted(number);
        let (form, op) = match (sample_form(number), gather_form(number)) {
            (Some(form), _) => (form, SampleOp::Filter),
            (None, Some(form)) => (form, self.gather_channel(instruction, &control, form)?),
            (None, None) => return Err(self.untranslated(instruction)),
        };
        let address = self.sample_address(instruction, &mut cursor, form, control.shape)?;
        if form.compare && op == SampleOp::Filter && control.data_mask != 1 {
            let reason = "a depth compare gives channel 0 only, and dmask asks for others";
            return Err(self.error(instruction, FIELD_IMAGE_FLAGS, reason));
        }
        let kind = ValueKind::Sample {
            op,
            image,
            sampler,
            coordinates: address.coordinates,
            level: address.level,
            compare: address.compare,
            offset: address.offset,
            clamp: address.clamp,
        };
        let vector = self.program.add_value(ValueType::Vector4, kind)?;
        let mask = match op {
            SampleOp::Gather(_) => 0b1111,
            _ => control.data_mask,
        };
        let values = self.enabled(vector, mask)?;
        self.write_results(instruction, &control, &values)
    }

    /// The channel a gather reads: the data mask's one bit. Vulkan gathers from level 0
    /// only, so only `_lz` forms have a rule, of a 2D image or array.
    fn gather_channel(
        &self,
        instruction: &Instruction,
        control: &ShapedImage,
        form: crate::model::image_form::SampleForm,
    ) -> Result<SampleOp, Error> {
        if form.level != LevelSource::Zero {
            let reason = "a gather from a level Vulkan can't choose has no rule";
            return Err(self.error(instruction, FIELD_IMAGE_FLAGS, reason));
        }
        if !matches!(control.shape, ImageShape::Plane | ImageShape::Layers) {
            return Err(self.error(instruction, FIELD_DIMENSION, "this gather has no rule"));
        }
        let mask = control.data_mask;
        if mask.count_ones() != 1 || (form.compare && mask != 1) {
            let reason = format!("a gather of channels {mask:#x} has no rule");
            return Err(self.error(instruction, FIELD_IMAGE_FLAGS, reason));
        }
        Ok(SampleOp::Gather(mask.trailing_zeros() as u8))
    }
}
