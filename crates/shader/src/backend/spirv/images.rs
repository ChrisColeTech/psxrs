//! Image reads: samples through a combined image and sampler, and texel fetches.

use rspirv::dr::Operand;
use rspirv::spirv::{Dim, ImageFormat, ImageOperands, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ImageShape, SampleLevel, ShaderStage, ValueId, ValueKind};

impl Emitter<'_> {
    /// The type an image of this shape is declared and loaded as: sampled, float texels.
    pub(super) fn image_type(&mut self, shape: ImageShape) -> Word {
        let (dim, arrayed) = match shape {
            ImageShape::Plane => (Dim::Dim2D, 0),
            ImageShape::Layers => (Dim::Dim2D, 1),
            ImageShape::Volume => (Dim::Dim3D, 0),
        };
        let float = self.types.float;
        self.builder
            .type_image(float, dim, 0, arrayed, 0, 1, ImageFormat::Unknown, None)
    }

    /// The loaded image behind an image value, its type and its shape.
    pub(super) fn loaded_image(
        &mut self,
        image: ValueId,
    ) -> Result<(Word, Word, ImageShape), Error> {
        let ValueKind::Image { shape, .. } = self.program.value(image)?.kind else {
            return Err(Error::Spirv(format!("value {} is not an image", image.0)));
        };
        if self.stored(image) {
            let text = format!("image {} is stored to and read: no rule", image.0);
            return Err(Error::Spirv(text));
        }
        let variable = self.id(image)?;
        let image_type = self.image_type(shape);
        let loaded = self
            .builder
            .load(image_type, None, variable, None, [])
            .map_err(backend_error)?;
        Ok((loaded, image_type, shape))
    }

    fn float_vector(&mut self, values: &[ValueId]) -> Result<Word, Error> {
        let mut floats = Vec::with_capacity(values.len());
        for value in values {
            floats.push(self.float(*value)?);
        }
        let float = self.types.float;
        let vector = self.builder.type_vector(float, floats.len() as u32);
        self.builder
            .composite_construct(vector, None, floats)
            .map_err(backend_error)
    }

    /// A constant vector of signed texel counts, one per coordinate that can be offset.
    fn texel_offset(&mut self, offset: [i8; 3], shape: ImageShape) -> Word {
        let int = self.types.int;
        let counts: Vec<Word> = offset[..shape.derivatives()]
            .iter()
            .map(|count| self.builder.constant_bit32(int, i32::from(*count) as u32))
            .collect();
        let vector = self.builder.type_vector(int, counts.len() as u32);
        self.builder.constant_composite(vector, counts)
    }

    pub(super) fn sample(&mut self, kind: &ValueKind) -> Result<Word, Error> {
        let ValueKind::Sample {
            image,
            sampler,
            coordinates,
            level,
            compare,
            offset,
        } = kind
        else {
            return Err(Error::Spirv("not a sample".into()));
        };
        let implicit = matches!(level, SampleLevel::Implicit | SampleLevel::Bias(_));
        if implicit && self.binary.stage != ShaderStage::Pixel {
            return Err(Error::Spirv(
                "an implicit-LOD sample outside a pixel shader is not emitted".into(),
            ));
        }
        let (image, image_type, shape) = self.loaded_image(*image)?;
        let sampler_variable = self.id(*sampler)?;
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
        let coordinate = self.float_vector(coordinates)?;
        // Image operands follow their mask bits in order: bias, lod, gradient, offset.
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
            extra.push(Operand::IdRef(self.texel_offset(*offset, shape)));
        }
        let optional = (!extra.is_empty()).then_some(mask);
        let (float, vec4) = (self.types.float, self.types.vec4);
        let builder = &mut self.builder;
        let Some(reference) = compare else {
            return if implicit {
                builder.image_sample_implicit_lod(vec4, None, combined, coordinate, optional, extra)
            } else {
                builder.image_sample_explicit_lod(vec4, None, combined, coordinate, mask, extra)
            }
            .map_err(backend_error);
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
        let (image, ..) = self.loaded_image(image)?;
        let mut texel = Vec::with_capacity(coordinates.len());
        for coordinate in coordinates {
            texel.push(self.id(*coordinate)?);
        }
        let word = self.types.word;
        let vector = self.builder.type_vector(word, texel.len() as u32);
        let at = self
            .builder
            .composite_construct(vector, None, texel)
            .map_err(backend_error)?;
        let lod = match lod {
            Some(lod) => self.id(lod)?,
            None => self.builder.constant_bit32(word, 0),
        };
        if self.binary.stage == ShaderStage::Compute {
            return self.fetch_inside(image, coordinates, lod);
        }
        let lod = [Operand::IdRef(lod)];
        self.builder
            .image_fetch(
                self.types.vec4,
                None,
                image,
                at,
                Some(ImageOperands::LOD),
                lod,
            )
            .map_err(backend_error)
    }
}
