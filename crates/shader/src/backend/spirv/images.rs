//! Image reads: samples through a combined image and sampler, and texel fetches.

use rspirv::dr::Operand;
use rspirv::spirv::{Capability, ImageOperands, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ImageShape, SampleLevel, SampleOp, ShaderStage, ValueId, ValueKind};

impl Emitter<'_> {
    /// The loaded image behind an image value, its type and its shape.
    pub(super) fn loaded_image(
        &mut self,
        image: ValueId,
    ) -> Result<(Word, Word, ImageShape), Error> {
        let Some(shape) = self.program.value(image)?.kind.image_shape() else {
            return Err(Error::Spirv(format!("value {} is not an image", image.0)));
        };
        if self.atomic(image) {
            let text = format!("image {} is used atomically and read: no rule", image.0);
            return Err(Error::Spirv(text));
        }
        let stored = self.stored(image);
        let image_type = match stored {
            true => self.storage_image_type(image, shape),
            false => self.bound_image_type(image, shape),
        };
        let variable = self.id(image)?;
        let loaded = self
            .builder
            .load(image_type, None, variable, None, [])
            .map_err(backend_error)?;
        self.non_uniform(image, &[loaded]);
        Ok((loaded, image_type, shape))
    }

    /// The image of a sample, which is never a stored one, with its sampler.
    fn combined(&mut self, image: ValueId, sampler: ValueId) -> Result<(Word, ImageShape), Error> {
        if self.stored(image) || self.texel_component(image) != self.types.float {
            let text = format!(
                "image {} is stored to or of integers, and sampled: no rule",
                image.0
            );
            return Err(Error::Spirv(text));
        }
        let (table, sampler_value) = (image, sampler);
        let (image, image_type, shape) = self.loaded_image(image)?;
        let sampler_variable = self.id(sampler)?;
        let sampler_type = self.builder.type_sampler();
        let sampled_type = self.builder.type_sampled_image(image_type);
        let sampler = self
            .builder
            .load(sampler_type, None, sampler_variable, None, [])
            .map_err(backend_error)?;
        let combined = self
            .builder
            .sampled_image(sampled_type, None, image, sampler)
            .map_err(backend_error)?;
        self.non_uniform_sample((table, sampler_value), sampler, combined);
        Ok((combined, shape))
    }

    /// The image operands of a level and an offset, in their mask bits' order: bias, lod,
    /// gradient, offset.
    fn level_operands(
        &mut self,
        level: &SampleLevel,
        offset: Option<[i8; 3]>,
        clamp: Option<ValueId>,
        shape: ImageShape,
    ) -> Result<(ImageOperands, Vec<Operand>), Error> {
        let (mut mask, mut extra) = (ImageOperands::NONE, Vec::new());
        match level {
            SampleLevel::Implicit => {}
            SampleLevel::Bias(bias) => {
                mask |= ImageOperands::BIAS;
                extra.push(Operand::IdRef(self.float(*bias)?));
            }
            SampleLevel::Lod(lod) => {
                mask |= ImageOperands::LOD;
                extra.push(Operand::IdRef(self.float(*lod)?));
            }
            SampleLevel::Zero => {
                mask |= ImageOperands::LOD;
                let zero = self.builder.constant_bit32(self.types.float, 0);
                extra.push(Operand::IdRef(zero));
            }
            SampleLevel::Gradient {
                horizontal,
                vertical,
            } => {
                mask |= ImageOperands::GRAD;
                extra.push(Operand::IdRef(self.float_vector(horizontal)?));
                extra.push(Operand::IdRef(self.float_vector(vertical)?));
            }
        }
        if let Some(offset) = offset {
            mask |= ImageOperands::CONST_OFFSET;
            extra.push(Operand::IdRef(self.texel_offset(offset, shape)));
        }
        // `_cl`: the device's `shaderResourceMinLod` (the device-images track's).
        if let Some(clamp) = clamp {
            self.builder.capability(Capability::MinLod);
            mask |= ImageOperands::MIN_LOD;
            extra.push(Operand::IdRef(self.float(clamp)?));
        }
        Ok((mask, extra))
    }

    pub(super) fn sample(&mut self, kind: &ValueKind) -> Result<Word, Error> {
        let ValueKind::Sample {
            op,
            image,
            sampler,
            coordinates,
            level,
            compare,
            offset,
            clamp,
        } = kind
        else {
            return Err(Error::Spirv("not a sample".into()));
        };
        let implicit = matches!(level, SampleLevel::Implicit | SampleLevel::Bias(_));
        let pixel = self.binary.stage == ShaderStage::Pixel;
        if (implicit || *op == SampleOp::Lod) && !pixel {
            return Err(Error::Spirv(
                "an implicit-LOD sample outside a pixel shader is not emitted".into(),
            ));
        }
        let (combined, shape) = self.combined(*image, *sampler)?;
        let coordinate = self.float_vector(coordinates)?;
        match op {
            SampleOp::Gather(channel) => {
                let (at, colour) = (coordinate, compare.is_none().then_some(*channel));
                let texels = self.gather(combined, at, *channel, *compare, *offset, shape)?;
                return self.degammaed_gather((*image, *sampler), colour, texels);
            }
            SampleOp::Lod => return self.query_lod(combined, coordinate),
            SampleOp::Filter => {}
        }
        let (mask, extra) = self.level_operands(level, *offset, *clamp, shape)?;
        let optional = (!extra.is_empty()).then_some(mask);
        let (float, vec4) = (self.types.float, self.types.vec4);
        let builder = &mut self.builder;
        let Some(reference) = compare else {
            let texel = if implicit {
                builder.image_sample_implicit_lod(vec4, None, combined, coordinate, optional, extra)
            } else {
                builder.image_sample_explicit_lod(vec4, None, combined, coordinate, mask, extra)
            };
            return self.degammaed((*image, *sampler), texel.map_err(backend_error)?);
        };
        let reference = self.float(*reference)?;
        let builder = &mut self.builder;
        let (image, at) = (combined, coordinate);
        let outcome = if implicit {
            builder
                .image_sample_dref_implicit_lod(float, None, image, at, reference, optional, extra)
        } else {
            builder.image_sample_dref_explicit_lod(float, None, image, at, reference, mask, extra)
        }
        .map_err(backend_error)?;
        // A compare gives one number; the translator lets a program read channel 0 only.
        self.builder
            .composite_construct(vec4, None, [outcome; 4])
            .map_err(backend_error)
    }

    pub(super) fn texel(
        &mut self,
        image: ValueId,
        coordinates: &[ValueId],
        lod: Option<ValueId>,
    ) -> Result<Word, Error> {
        if self.stored(image) {
            return self.read_stored(image, coordinates, lod);
        }
        if self.fetched(image).is_some() {
            return self.fetch_own(image);
        }
        let component = self.texel_component(image);
        let (image, ..) = self.loaded_image(image)?;
        let at = self.word_vector(coordinates)?;
        let lod = match lod {
            Some(lod) => self.id(lod)?,
            None => self.builder.constant_bit32(self.types.word, 0),
        };
        if self.binary.stage == ShaderStage::Compute {
            return self.fetch_inside((image, component), coordinates, lod);
        }
        let (vec4, lod) = (self.types.vec4, [Operand::IdRef(lod)]);
        let operands = Some(ImageOperands::LOD);
        let fetched = self
            .builder
            .image_fetch(vec4, None, image, at, operands, lod);
        fetched.map_err(backend_error)
    }
}
