//! Conversions and bit operations of the vector ALU. A float converted to an integer
//! saturates and NaN gives 0 (Sea Islands ISA, `V_CVT_I32_F32`, `V_CVT_U32_F32`).

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use crate::model::Error;

impl Emitter<'_> {
    pub(super) fn conversion(&mut self, name: &str) -> Result<Option<Word>, Error> {
        let (f32_ty, u32_ty) = (self.ty.f32, self.ty.u32);
        let value = match name {
            "v_cvt_f32_i32" | "v_cvt_f32_u32" => {
                let word = self.source(0)?;
                let op = match name.ends_with("i32") {
                    true => Op::ConvertSToF,
                    false => Op::ConvertUToF,
                };
                let value = self.op(op, f32_ty, &[word])?;
                return self.float_result(value).map(Some);
            }
            "v_cvt_f32_ubyte0" | "v_cvt_f32_ubyte1" | "v_cvt_f32_ubyte2" | "v_cvt_f32_ubyte3" => {
                let byte = u32::from(name.as_bytes()[name.len() - 1] - b'0');
                let word = self.source(0)?;
                let (offset, width) = (self.u(byte * 8), self.u(8));
                let byte = self.op(Op::BitFieldUExtract, u32_ty, &[word, offset, width])?;
                let value = self.op(Op::ConvertUToF, f32_ty, &[byte])?;
                return self.float_result(value).map(Some);
            }
            "v_cvt_i32_f32" | "v_cvt_u32_f32" | "v_cvt_flr_i32_f32" | "v_cvt_rpi_i32_f32" => {
                let mut value = self.float_source(0)?;
                if name == "v_cvt_flr_i32_f32" {
                    value = self.ext(GLOp::Floor, f32_ty, &[value])?;
                }
                if name == "v_cvt_rpi_i32_f32" {
                    let half = self.fl(0.5);
                    value = self.op(Op::FAdd, f32_ty, &[value, half])?;
                    value = self.ext(GLOp::Floor, f32_ty, &[value])?;
                }
                self.saturate(value, name == "v_cvt_u32_f32")?
            }
            "v_cvt_f16_f32" | "v_cvt_pkrtz_f16_f32" => {
                let low = self.float_source(0)?;
                let high = match name == "v_cvt_f16_f32" {
                    true => self.fl(0.0),
                    false => self.float_source(1)?,
                };
                let vector = self.b.type_vector(f32_ty, 2);
                let pair = self.op(Op::CompositeConstruct, vector, &[low, high])?;
                self.ext(GLOp::PackHalf2x16, u32_ty, &[pair])?
            }
            "v_cvt_f32_f16" => {
                let word = self.source(0)?;
                let vector = self.b.type_vector(f32_ty, 2);
                let pair = self.ext(GLOp::UnpackHalf2x16, vector, &[word])?;
                let value = self.b.composite_extract(f32_ty, None, pair, [0]);
                let value = value.map_err(super::core::spirv_error)?;
                return self.float_result(value).map(Some);
            }
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    /// A float as a 32-bit integer, saturated; NaN gives 0.
    fn saturate(&mut self, value: Word, unsigned: bool) -> Result<Word, Error> {
        let (f32_ty, u32_ty) = (self.ty.f32, self.ty.u32);
        let (low, high, op) = match unsigned {
            true => (0.0, 4_294_967_040.0, Op::ConvertFToU),
            false => (-2_147_483_648.0, 2_147_483_520.0, Op::ConvertFToS),
        };
        let (low, high) = (self.fl(low), self.fl(high));
        let clamped = self.ext(GLOp::FClamp, f32_ty, &[value, low, high])?;
        let converted = self.op(op, u32_ty, &[clamped])?;
        let nan = self.op(Op::IsNan, self.ty.bool, &[value])?;
        let zero = self.u(0);
        let converted = self.select(nan, zero, converted)?;
        // Past the largest float below the limit: the limit itself.
        let limit = self.fl(if unsigned {
            4_294_967_296.0
        } else {
            2_147_483_648.0
        });
        let over = self.test(Op::FOrdGreaterThanEqual, value, limit)?;
        let most = self.u(if unsigned { u32::MAX } else { i32::MAX as u32 });
        self.select(over, most, converted)
    }

    pub(super) fn bits(&mut self, name: &str) -> Result<Option<Word>, Error> {
        let ty = self.ty.u32;
        let value = match name {
            "v_not_b32" => {
                let word = self.source(0)?;
                self.op(Op::Not, ty, &[word])?
            }
            "v_bfrev_b32" => {
                let word = self.source(0)?;
                self.op(Op::BitReverse, ty, &[word])?
            }
            "v_bcnt_u32_b32" => {
                let (word, added) = (self.source(0)?, self.source(1)?);
                let counted = self.op(Op::BitCount, ty, &[word])?;
                self.uop(Op::IAdd, counted, added)?
            }
            "v_ffbl_b32" => {
                let word = self.source(0)?;
                self.ext(GLOp::FindILsb, ty, &[word])?
            }
            // The first set bit from the top, counted from bit 31; -1 when none.
            "v_ffbh_u32" | "v_ffbh_i32" => {
                let word = self.source(0)?;
                let which = match name.ends_with("i32") {
                    true => GLOp::FindSMsb,
                    false => GLOp::FindUMsb,
                };
                let found = self.ext(which, ty, &[word])?;
                let thirty_one = self.u(31);
                let from_top = self.uop(Op::ISub, thirty_one, found)?;
                let none = self.u(u32::MAX);
                let missing = self.test(Op::IEqual, found, none)?;
                self.select(missing, none, from_top)?
            }
            "v_bfm_b32" => {
                let (width, offset) = (self.source(0)?, self.source(1)?);
                let mask = self.u(31);
                let (width, offset) = (
                    self.uop(Op::BitwiseAnd, width, mask)?,
                    self.uop(Op::BitwiseAnd, offset, mask)?,
                );
                let one = self.u(1);
                let ones = self.uop(Op::ShiftLeftLogical, one, width)?;
                let ones = self.uop(Op::ISub, ones, one)?;
                self.uop(Op::ShiftLeftLogical, ones, offset)?
            }
            "v_bfe_u32" | "v_bfe_i32" => {
                let (word, offset, width) = (self.source(0)?, self.source(1)?, self.source(2)?);
                let mask = self.u(31);
                let offset = self.uop(Op::BitwiseAnd, offset, mask)?;
                let width = self.uop(Op::BitwiseAnd, width, mask)?;
                self.field(word, offset, width, name.ends_with("i32"))?
            }
            "v_bfi_b32" => {
                let (mask, yes, no) = (self.source(0)?, self.source(1)?, self.source(2)?);
                let kept = self.uop(Op::BitwiseAnd, mask, yes)?;
                let inverse = self.op(Op::Not, ty, &[mask])?;
                let other = self.uop(Op::BitwiseAnd, inverse, no)?;
                self.uop(Op::BitwiseOr, kept, other)?
            }
            "v_alignbit_b32" | "v_alignbyte_b32" => {
                let (high, low, shift) = (self.source(0)?, self.source(1)?, self.source(2)?);
                let shift = match name == "v_alignbyte_b32" {
                    true => {
                        let (three, eight) = (self.u(3), self.u(8));
                        let bytes = self.uop(Op::BitwiseAnd, shift, three)?;
                        self.uop(Op::IMul, bytes, eight)?
                    }
                    false => {
                        let mask = self.u(31);
                        self.uop(Op::BitwiseAnd, shift, mask)?
                    }
                };
                let down = self.uop(Op::ShiftRightLogical, low, shift)?;
                let thirty_two = self.u(32);
                let up_by = self.uop(Op::ISub, thirty_two, shift)?;
                let up = self.uop(Op::ShiftLeftLogical, high, up_by)?;
                let zero = self.u(0);
                let none = self.test(Op::IEqual, shift, zero)?;
                let up = self.select(none, zero, up)?;
                self.uop(Op::BitwiseOr, down, up)?
            }
            _ => return Ok(None),
        };
        Ok(Some(value))
    }
}
