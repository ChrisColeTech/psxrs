//! `v_cvt_pknorm_u16_f32` and `v_cvt_pknorm_i16_f32`: two floats packed as 16-bit normalized
//! integers, the first in the low half, clamping and rounding to nearest even.
//! reference-matched: shadPS4 `frontend/translate/vector_alu.cpp:840-850` (`Pack2x16`),
//! `ir/ir_emitter.cpp:1001-1009` (`PackUnorm2x16`/`PackSnorm2x16`).

use crate::constants::HALF_BITS;
use crate::model::{BinaryOp, Error, UnaryOp, ValueId};
use crate::translate::Translator;

const LOW: u32 = 0xffff;
const UNORM_SCALE: f32 = 65535.0;
const SNORM_SCALE: f32 = 32767.0;
const ONE: f32 = 1.0;
const NEGATIVE_ONE: f32 = -1.0;

impl Translator<'_> {
    /// One float as a normalized 16-bit integer in the low bits of its word.
    fn normalized_half(&mut self, signed: bool, value: ValueId) -> Result<ValueId, Error> {
        let clamped = match signed {
            true => {
                let least = self.constant(NEGATIVE_ONE.to_bits())?;
                let most = self.constant(ONE.to_bits())?;
                let at_least = self.binary(BinaryOp::FloatMaximum, value, least)?;
                self.binary(BinaryOp::FloatMinimum, at_least, most)?
            }
            false => self.unary(UnaryOp::Saturate, value)?,
        };
        let scale = match signed {
            true => SNORM_SCALE,
            false => UNORM_SCALE,
        };
        let scale = self.constant(scale.to_bits())?;
        let scaled = self.binary(BinaryOp::FloatMultiply, clamped, scale)?;
        let rounded = self.unary(UnaryOp::RoundEven, scaled)?;
        let integer = match signed {
            true => self.unary(UnaryOp::FloatToSigned, rounded)?,
            false => self.unary(UnaryOp::FloatToUnsigned, rounded)?,
        };
        let mask = self.constant(LOW)?;
        self.binary(BinaryOp::And, integer, mask)
    }

    /// Two floats (`[low, high]`) packed as normalized 16-bit integers, signed or unsigned.
    pub(in crate::translate) fn packed_norm(
        &mut self,
        signed: bool,
        [low, high]: [ValueId; 2],
    ) -> Result<ValueId, Error> {
        let low = self.normalized_half(signed, low)?;
        let high = self.normalized_half(signed, high)?;
        let shift = self.constant(HALF_BITS)?;
        let high = self.binary(BinaryOp::ShiftLeft, high, shift)?;
        self.binary(BinaryOp::Or, low, high)
    }
}
