//! A sample through an S# that forces sRGB decoding (`SQ_TEX_SAMPLER_WORD0.FORCE_DEGAMMA`,
//! bit 20): the console decodes the red, green and blue it read, whatever the T#'s number
//! type, and leaves alpha. A Vulkan sampler has no such state, and one image is sampled
//! through samplers with and without it (First Light's anti-aliasing pass reads its source
//! both ways and encodes only what it read decoded), so the module decodes the sample's
//! result. The draw lists the samplers that force it and the images whose views decode
//! already (`ShaderRegisters::degamma`), which are not decoded twice.
//! reference-matched: shadPS4 keeps `force_degamma` in its sampler and decodes in the
//! shader when the image is not an sRGB one; no code taken.

use rspirv::spirv::Word;

use super::super::{Emitter, backend_error};
use crate::model::{Error, ValueId};

/// The sRGB transfer function's constants (IEC 61966-2-1).
const LINEAR_BELOW: f32 = 0.04045;
const LINEAR_SCALE: f32 = 1.0 / 12.92;
const OFFSET: f32 = 0.055;
const POWER_SCALE: f32 = 1.0 / 1.055;
const POWER: f32 = 2.4;

impl Emitter<'_> {
    fn sampled_binding(&self, value: ValueId) -> Option<u32> {
        let plan = &self.analysis.discovery.resources;
        let samplers = plan.samplers.iter().map(|it| (it.value, it.binding));
        let images = plan.images.iter().map(|it| (it.value, it.binding));
        let built = plan.built_images.iter().map(|it| (it.value, it.binding));
        let mut all = samplers.chain(images).chain(built);
        all.find(|(found, _)| *found == value).map(|it| it.1)
    }

    /// Whether a sample of `image` through `sampler` is decoded by the module.
    fn degammas(&self, image: ValueId, sampler: ValueId) -> bool {
        let listed = |value: ValueId| {
            let binding = self.sampled_binding(value);
            binding.is_some_and(|it| self.binary.registers.degamma.contains(&it))
        };
        listed(sampler) && !listed(image)
    }

    /// One sRGB-encoded channel as its linear value.
    fn decoded(&mut self, encoded: Word) -> Result<Word, Error> {
        use rspirv::spirv::GLOp;
        let (float, boolean) = (self.types.float, self.builder.type_bool());
        let constants = [LINEAR_BELOW, LINEAR_SCALE, OFFSET, POWER_SCALE, POWER];
        let [below, scale, offset, power_scale, power] =
            constants.map(|it| self.float_constant(it));
        let builder = &mut self.builder;
        let low = (builder.f_mul(float, None, encoded, scale)).map_err(backend_error)?;
        let raised = (builder.f_add(float, None, encoded, offset)).map_err(backend_error)?;
        let base = (builder.f_mul(float, None, raised, power_scale)).map_err(backend_error)?;
        let high = self.glsl(GLOp::Pow, &[base, power])?;
        let builder = &mut self.builder;
        let is_low = (builder.f_ord_less_than_equal(boolean, None, encoded, below))
            .map_err(backend_error)?;
        (builder.select(float, None, is_low, low, high)).map_err(backend_error)
    }

    /// A sample's four channels, its colour decoded when its sampler forces that.
    pub(in crate::backend::spirv) fn degammaed(
        &mut self,
        (image, sampler): (ValueId, ValueId),
        texel: Word,
    ) -> Result<Word, Error> {
        if !self.degammas(image, sampler) {
            return Ok(texel);
        }
        let (float, vec4) = (self.types.float, self.types.vec4);
        let mut channels = [texel; 4];
        for (index, channel) in (0..).zip(channels.iter_mut()) {
            let builder = &mut self.builder;
            let read =
                (builder.composite_extract(float, None, texel, [index])).map_err(backend_error)?;
            *channel = match index {
                3 => read,
                _ => self.decoded(read)?,
            };
        }
        (self.builder.composite_construct(vec4, None, channels)).map_err(backend_error)
    }
}
