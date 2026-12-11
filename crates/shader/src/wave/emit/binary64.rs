//! A gfx7 wave's binary64 in software (`v_*_f64`, `v_cvt_*_f64`), over `u64` bits: the device
//! reports `shaderFloat64 = false`, so no SPIR-V `double` can be emitted. Every operation is the
//! IEEE 754 round-to-nearest-even one; `docs/waves/M7.md` records the provenance. A 64-bit VGPR
//! pair is its low word then its high word, as the ISA stores it.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::model::Error;

pub(super) const SIGN: u64 = 1 << 63;
pub(super) const FRAC: u64 = (1 << 52) - 1;
pub(super) const INF: u64 = 0x7ff << 52;
pub(super) const QNAN: u64 = 0x7ff8_0000_0000_0000;

/// An `f64`'s fields: its sign bits, its biased exponent (0 or the subnormal's 1), its
/// significand with the hidden bit when normal, and the three classes the rules branch on.
pub(super) struct Unpacked {
    pub sign: Word,
    pub exp: Word,
    pub sig: Word,
    pub nan: Word,
    pub inf: Word,
    pub zero: Word,
}

impl Emitter<'_> {
    /// A source `f64`, with VOP3's `abs` and then `neg`.
    pub(super) fn f64_source(&mut self, index: usize) -> Result<Word, Error> {
        let operand = self.instruction().sources[index];
        let (low, high) = self.read_pair(operand)?;
        let mut value = self.bin64((low, high))?;
        let (absolute, negate, _, _) = self.modifiers();
        if absolute >> index & 1 != 0 {
            let mask = self.k64(!SIGN);
            value = self.u64and(value, mask)?;
        }
        if negate >> index & 1 != 0 {
            let sign = self.k64(SIGN);
            value = self.u64xor(value, sign)?;
        }
        Ok(value)
    }

    /// Writes an `f64` result to the instruction's destination pair, in active lanes.
    pub(super) fn write_f64(&mut self, value: Word) -> Result<(), Error> {
        let (low, high) = self.pair64(value)?;
        let active = self.active()?;
        let destination = self.instruction().destination;
        self.write_lane(destination, low, active)?;
        let next = self.next_operand(destination, 1)?;
        self.write_lane(next, high, active)
    }

    /// The instruction, when it is one of the binary64 forms; `false` otherwise.
    pub(super) fn binary64(&mut self, name: &str) -> Result<bool, Error> {
        let (add, mul, fma, rcp) = (
            self.f64calls.add,
            self.f64calls.mul,
            self.f64calls.fma,
            self.f64calls.rcp,
        );
        let (cvt_i32, cvt_u32, cvt_f32, to_f32) = (
            self.f64calls.cvt_i32,
            self.f64calls.cvt_u32,
            self.f64calls.cvt_f32,
            self.f64calls.to_f32,
        );
        let u64_ty = self.ty.u64;
        let value = match name {
            "v_add_f64" => {
                let (a, b) = (self.f64_source(0)?, self.f64_source(1)?);
                self.f64_call(u64_ty, add, &[a, b])?
            }
            "v_mul_f64" => {
                let (a, b) = (self.f64_source(0)?, self.f64_source(1)?);
                self.f64_call(u64_ty, mul, &[a, b])?
            }
            "v_fma_f64" => {
                let (a, b) = (self.f64_source(0)?, self.f64_source(1)?);
                let c = self.f64_source(2)?;
                self.f64_call(u64_ty, fma, &[a, b, c])?
            }
            "v_rcp_f64" => {
                let a = self.f64_source(0)?;
                self.f64_call(u64_ty, rcp, &[a])?
            }
            "v_cvt_f64_i32" => {
                let word = self.source(0)?;
                self.f64_call(u64_ty, cvt_i32, &[word])?
            }
            "v_cvt_f64_u32" => {
                let word = self.source(0)?;
                self.f64_call(u64_ty, cvt_u32, &[word])?
            }
            "v_cvt_f64_f32" => {
                let word = self.source(0)?;
                self.f64_call(u64_ty, cvt_f32, &[word])?
            }
            "v_cvt_f32_f64" => {
                let value = self.f64_source(0)?;
                let word = self.f64_call(self.ty.u32, to_f32, &[value])?;
                let active = self.active()?;
                let destination = self.instruction().destination;
                return self.write_lane(destination, word, active).map(|()| true);
            }
            _ => return Ok(false),
        };
        self.write_f64(value)?;
        Ok(true)
    }
}

/// Splits an `f64`'s bits. `exp` is a signed word, 1 for a subnormal (or zero).
pub(super) fn unpack(emitter: &mut Emitter<'_>, value: Word) -> Result<Unpacked, Error> {
    let sign_mask = emitter.k64(SIGN);
    let sign = emitter.u64and(value, sign_mask)?;
    let fifty_two = emitter.k64(52);
    let exp_mask = emitter.k64(0x7ff);
    let raw = emitter.u64shift(Op::ShiftRightLogical, value, fifty_two)?;
    let raw = emitter.u64and(raw, exp_mask)?;
    let raw32 = emitter.u32_of_u64(raw)?;
    let frac_mask = emitter.k64(FRAC);
    let frac = emitter.u64and(value, frac_mask)?;
    let zero64 = emitter.k64(0);
    let zero_raw = emitter.eq64(raw, zero64)?;
    let one_i = emitter.i32k(1);
    let raw_i = emitter.i32_of_u32(raw32)?;
    let exp = emitter.i32sel(zero_raw, one_i, raw_i)?;
    let hidden = emitter.k64(1 << 52);
    let normal_sig = emitter.u64or(frac, hidden)?;
    let sig = emitter.u64sel(zero_raw, frac, normal_sig)?;
    let top = emitter.u(0x7ff);
    let is_top = emitter.test(Op::IEqual, raw32, top)?;
    let no_frac = emitter.eq64(frac, zero64)?;
    let has_frac = {
        let ty = emitter.ty.bool;
        emitter.op(Op::LogicalNot, ty, &[no_frac])?
    };
    let nan = emitter.bool_and(is_top, has_frac)?;
    let inf = emitter.bool_and(is_top, no_frac)?;
    let no_sign = emitter.k64(!SIGN);
    let body = emitter.u64and(value, no_sign)?;
    let zero = emitter.eq64(body, zero64)?;
    Ok(Unpacked {
        sign,
        exp,
        sig,
        nan,
        inf,
        zero,
    })
}
