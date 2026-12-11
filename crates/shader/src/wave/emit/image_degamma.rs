//! A sample through an S# that forces sRGB decoding (`SQ_TEX_SAMPLER_WORD0.FORCE_DEGAMMA`,
//! bit 20), in the wave model: as a draw's (`backend/spirv/image_stores/image_degamma.rs`),
//! the red, green and blue read are decoded and alpha left, unless the T#'s number type is
//! sRGB, whose view decodes already. The slot's T# and S# are words of the params the module
//! checks its registers against, so the choice is made at run time and one module serves
//! both kinds of sampler. A gather's four values are one channel's: all decoded, or none
//! when the channel is alpha.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use crate::constants::wave::{PARAM_SAMPLER_WORD, PARAM_SLOT_WORDS, PARAM_USER_WORDS};
use crate::model::{Error, TexelNumber};
use crate::wave::images::ImageRead;

const FORCE_DEGAMMA: u32 = 1 << 20;
/// The T#'s number type: bits 26 to 29 of its second word; 9 is sRGB.
const NUMBER_WORD: u32 = 1;
const NUMBER_SHIFT: u32 = 26;
const NUMBER_MASK: u32 = 0xf;
const SRGB: u32 = 9;
/// The sRGB transfer function's constants (IEC 61966-2-1).
const LINEAR_BELOW: f32 = 0.04045;
const LINEAR_SCALE: f32 = 1.0 / 12.92;
const OFFSET: f32 = 0.055;
const POWER_SCALE: f32 = 1.0 / 1.055;
const POWER: f32 = 2.4;

impl Emitter<'_> {
    fn slot_word(&mut self, slot: usize, word: u32) -> Result<Word, Error> {
        let place = self.u(PARAM_USER_WORDS + slot as u32 * PARAM_SLOT_WORDS + word);
        let pointer = self.storage_word(self.io.params, place)?;
        self.load(pointer)
    }

    /// Whether slot `slot`'s S# forces the decoding and its T# does not decode already.
    fn forces_degamma(&mut self, slot: usize) -> Result<Word, Error> {
        let sampler = self.slot_word(slot, PARAM_SAMPLER_WORD)?;
        let texture = self.slot_word(slot, NUMBER_WORD)?;
        let bit = self.u(FORCE_DEGAMMA);
        let forced = self.uop(Op::BitwiseAnd, sampler, bit)?;
        let forced = self.nonzero(forced)?;
        let (shift, mask, srgb) = (self.u(NUMBER_SHIFT), self.u(NUMBER_MASK), self.u(SRGB));
        let number = self.uop(Op::ShiftRightLogical, texture, shift)?;
        let number = self.uop(Op::BitwiseAnd, number, mask)?;
        let plain = self.test(Op::INotEqual, number, srgb)?;
        self.test(Op::LogicalAnd, forced, plain)
    }

    /// One sRGB-encoded channel as its linear value.
    fn decoded(&mut self, encoded: Word) -> Result<Word, Error> {
        let ty = self.ty.f32;
        let [below, scale, offset, power_scale, power] =
            [LINEAR_BELOW, LINEAR_SCALE, OFFSET, POWER_SCALE, POWER].map(|it| self.fl(it));
        let low = self.op(Op::FMul, ty, &[encoded, scale])?;
        let raised = self.op(Op::FAdd, ty, &[encoded, offset])?;
        let base = self.op(Op::FMul, ty, &[raised, power_scale])?;
        let high = self.ext(GLOp::Pow, ty, &[base, power])?;
        let is_low = self.test(Op::FOrdLessThanEqual, encoded, below)?;
        self.op(Op::Select, ty, &[is_low, low, high])
    }

    /// What a sample or a gather of slot `slot` read, its colour decoded when the slot's S#
    /// forces that. A fetch has no sampler, and integer texels are no colour.
    pub(super) fn degammaed(
        &mut self,
        (slot, read, number): (usize, ImageRead, TexelNumber),
        texel: Word,
    ) -> Result<Word, Error> {
        let colour: &[u32] = match read {
            ImageRead::Sample { .. } => &[0, 1, 2],
            ImageRead::Gather { channel: 0..=2 } => &[0, 1, 2, 3],
            _ => &[],
        };
        if colour.is_empty() || number != TexelNumber::Float {
            return Ok(texel);
        }
        let forces = self.forces_degamma(slot)?;
        let ty = self.ty.f32;
        let vec4 = self.b.type_vector(ty, 4);
        let mut channels = [texel; 4];
        for (index, channel) in (0..).zip(channels.iter_mut()) {
            let extracted = self.b.composite_extract(ty, None, texel, [index]);
            let extracted = extracted.map_err(super::core::spirv_error)?;
            *channel = match colour.contains(&index) {
                true => {
                    let linear = self.decoded(extracted)?;
                    self.op(Op::Select, ty, &[forces, linear, extracted])?
                }
                false => extracted,
            };
        }
        let built = self.b.composite_construct(vec4, None, channels);
        built.map_err(super::core::spirv_error)
    }
}
