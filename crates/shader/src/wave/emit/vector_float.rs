//! Float operations of the vector ALU, with VOP3's source modifiers (`abs` then `neg`) and
//! result modifiers (`omod` then `clamp` to [0, 1]). The legacy multiplies give 0 for 0 times
//! anything (Sea Islands ISA, `V_MUL_LEGACY_F32`); `v_sin_f32`/`v_cos_f32` take turns, not
//! radians; `v_rcp_iflag_f32` is `v_rcp_f32`.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use crate::model::Error;

impl Emitter<'_> {
    /// Source `index` as a float, with its VOP3 modifiers.
    pub fn float_source(&mut self, index: usize) -> Result<Word, Error> {
        let word = self.source(index)?;
        let mut value = self.float_of(word)?;
        let (absolute, negate, _, _) = self.modifiers();
        let ty = self.ty.f32;
        if absolute >> index & 1 != 0 {
            value = self.ext(GLOp::FAbs, ty, &[value])?;
        }
        if negate >> index & 1 != 0 {
            value = self.op(Op::FNegate, ty, &[value])?;
        }
        Ok(value)
    }

    /// A float result as a word, after the output modifier and the clamp.
    pub fn float_result(&mut self, value: Word) -> Result<Word, Error> {
        let (_, _, clamp, output) = self.modifiers();
        let ty = self.ty.f32;
        let mut value = value;
        let scale = match output {
            1 => Some(2.0),
            2 => Some(4.0),
            3 => Some(0.5),
            _ => None,
        };
        if let Some(scale) = scale {
            let scale = self.fl(scale);
            value = self.op(Op::FMul, ty, &[value, scale])?;
        }
        if clamp {
            let (zero, one) = (self.fl(0.0), self.fl(1.0));
            value = self.ext(GLOp::FClamp, ty, &[value, zero, one])?;
        }
        self.word_of(value)
    }

    fn legacy_multiply(&mut self, left: Word, right: Word) -> Result<Word, Error> {
        let ty = self.ty.f32;
        let product = self.op(Op::FMul, ty, &[left, right])?;
        let zero = self.fl(0.0);
        let left_zero = self.test(Op::FOrdEqual, left, zero)?;
        let right_zero = self.test(Op::FOrdEqual, right, zero)?;
        let either = self.test(Op::LogicalOr, left_zero, right_zero)?;
        self.op(Op::Select, ty, &[either, zero, product])
    }

    pub(super) fn float(&mut self, name: &str) -> Result<Option<Word>, Error> {
        let Some(kind) = name
            .strip_suffix("_f32")
            .and_then(|it| it.strip_prefix("v_"))
        else {
            return self.conversion(name);
        };
        let ty = self.ty.f32;
        let value = match kind {
            "add" | "sub" | "subrev" | "mul" | "min" | "max" | "mul_legacy" | "ldexp"
            | "min_legacy" | "max_legacy" => {
                let (mut left, mut right) = (self.float_source(0)?, self.float_source(1)?);
                if kind == "subrev" {
                    (left, right) = (right, left);
                }
                match kind {
                    "add" => self.op(Op::FAdd, ty, &[left, right])?,
                    "sub" | "subrev" => self.op(Op::FSub, ty, &[left, right])?,
                    "mul" => self.op(Op::FMul, ty, &[left, right])?,
                    "mul_legacy" => self.legacy_multiply(left, right)?,
                    "min" | "min_legacy" => self.ext(GLOp::NMin, ty, &[left, right])?,
                    "max" | "max_legacy" => self.ext(GLOp::NMax, ty, &[left, right])?,
                    _ => {
                        let exponent = self.source(1)?;
                        self.ext(GLOp::Ldexp, ty, &[left, exponent])?
                    }
                }
            }
            "mac" | "mac_legacy" | "mad" | "mad_legacy" | "fma" | "madmk" | "madak" => {
                let (a, b) = (self.float_source(0)?, self.float_source(1)?);
                let (a, b, c) = match kind {
                    "mac" | "mac_legacy" => {
                        let destination = self.instruction().destination;
                        let word = self.read(destination)?;
                        (a, b, self.float_of(word)?)
                    }
                    // `v_madmk_f32`: S0 * K + S1; `v_madak_f32`: S0 * S1 + K.
                    "madmk" => {
                        let k = self.source(2)?;
                        (a, self.float_of(k)?, b)
                    }
                    _ => (a, b, self.float_source(2)?),
                };
                let product = match kind.ends_with("legacy") {
                    true => self.legacy_multiply(a, b)?,
                    false => self.op(Op::FMul, ty, &[a, b])?,
                };
                match kind {
                    "fma" => self.ext(GLOp::Fma, ty, &[a, b, c])?,
                    _ => self.op(Op::FAdd, ty, &[product, c])?,
                }
            }
            "min3" | "max3" | "med3" => {
                let (a, b, c) = (
                    self.float_source(0)?,
                    self.float_source(1)?,
                    self.float_source(2)?,
                );
                let (low, high) = (
                    self.ext(GLOp::NMin, ty, &[a, b])?,
                    self.ext(GLOp::NMax, ty, &[a, b])?,
                );
                match kind {
                    "min3" => self.ext(GLOp::NMin, ty, &[low, c])?,
                    "max3" => self.ext(GLOp::NMax, ty, &[high, c])?,
                    _ => {
                        let capped = self.ext(GLOp::NMin, ty, &[high, c])?;
                        self.ext(GLOp::NMax, ty, &[low, capped])?
                    }
                }
            }
            "cubeid" | "cubesc" | "cubetc" | "cubema" => self.cube(kind)?,
            _ => match self.float_unary(kind)? {
                Some(value) => value,
                None => return self.conversion(name),
            },
        };
        self.float_result(value).map(Some)
    }

    fn float_unary(&mut self, kind: &str) -> Result<Option<Word>, Error> {
        let which = match kind {
            "trunc" => GLOp::Trunc,
            "ceil" => GLOp::Ceil,
            "rndne" => GLOp::RoundEven,
            "floor" => GLOp::Floor,
            "exp" | "exp_legacy" => GLOp::Exp2,
            "log" | "log_legacy" | "log_clamp" => GLOp::Log2,
            "rsq" | "rsq_legacy" | "rsq_clamp" => GLOp::InverseSqrt,
            "sqrt" => GLOp::Sqrt,
            "sin" => GLOp::Sin,
            "cos" => GLOp::Cos,
            "fract" | "rcp" | "rcp_iflag" | "rcp_legacy" | "rcp_clamp" | "frexp_mant" => {
                return self.float_unary_more(kind).map(Some);
            }
            _ => return Ok(None),
        };
        let ty = self.ty.f32;
        let mut value = self.float_source(0)?;
        if matches!(which, GLOp::Sin | GLOp::Cos) {
            let turn = self.fl(std::f32::consts::TAU);
            value = self.op(Op::FMul, ty, &[value, turn])?;
        }
        self.ext(which, ty, &[value]).map(Some)
    }

    fn float_unary_more(&mut self, kind: &str) -> Result<Word, Error> {
        let ty = self.ty.f32;
        let value = self.float_source(0)?;
        match kind {
            "fract" => {
                let floor = self.ext(GLOp::Floor, ty, &[value])?;
                let fraction = self.op(Op::FSub, ty, &[value, floor])?;
                // Below 1.0: `0x3f7fffff` (Sea Islands ISA, `V_FRACT_F32`).
                let below_one = self.fl(f32::from_bits(0x3f7f_ffff));
                self.ext(GLOp::NMin, ty, &[fraction, below_one])
            }
            "frexp_mant" => {
                let ty_struct = self.b.type_struct([ty, self.ty.u32]);
                let both = self.ext(GLOp::FrexpStruct, ty_struct, &[value])?;
                let mantissa = self.b.composite_extract(ty, None, both, [0]);
                mantissa.map_err(super::core::spirv_error)
            }
            _ => {
                let one = self.fl(1.0);
                self.op(Op::FDiv, ty, &[one, value])
            }
        }
    }
}
