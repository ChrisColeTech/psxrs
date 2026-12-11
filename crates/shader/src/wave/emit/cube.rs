//! `v_cube*_f32` in the wave model, the draw path's rule (`translate/cube.rs`): which face of
//! a cube map a direction (x, y, z) points at, and where on it. The major axis is z when |z|
//! is at least |x| and |y|, else y when |y| is at least |x|, else x. Faces are +x, -x, +y,
//! -y, +z, -z (0-5); `v_cubema_f32` gives twice the major axis.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use crate::model::Error;

impl Emitter<'_> {
    fn float_select(&mut self, condition: Word, yes: Word, no: Word) -> Result<Word, Error> {
        let ty = self.ty.f32;
        self.op(Op::Select, ty, &[condition, yes, no])
    }

    /// `value < 0 ? negative : otherwise`.
    fn by_sign(&mut self, value: Word, negative: Word, otherwise: Word) -> Result<Word, Error> {
        let zero = self.fl(0.0);
        let below = self.test(Op::FOrdLessThan, value, zero)?;
        self.float_select(below, negative, otherwise)
    }

    /// `kind` is `cubeid`, `cubesc`, `cubetc` or `cubema`; the result before the result
    /// modifiers.
    pub(super) fn cube(&mut self, kind: &str) -> Result<Word, Error> {
        let ty = self.ty.f32;
        let (x, y, z) = (
            self.float_source(0)?,
            self.float_source(1)?,
            self.float_source(2)?,
        );
        let size = |emitter: &mut Self, value| emitter.ext(GLOp::FAbs, ty, &[value]);
        let (size_x, size_y, size_z) = (size(self, x)?, size(self, y)?, size(self, z)?);
        let z_over_x = self.test(Op::FOrdGreaterThanEqual, size_z, size_x)?;
        let z_over_y = self.test(Op::FOrdGreaterThanEqual, size_z, size_y)?;
        let z_major = self.test(Op::LogicalAnd, z_over_x, z_over_y)?;
        let y_major = self.test(Op::FOrdGreaterThanEqual, size_y, size_x)?;
        let negate = |emitter: &mut Self, value| emitter.op(Op::FNegate, ty, &[value]);
        let [on_x, on_y, on_z] = match kind {
            "cubeid" => {
                let faces = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0].map(|it| self.fl(it));
                [
                    self.by_sign(x, faces[1], faces[0])?,
                    self.by_sign(y, faces[3], faces[2])?,
                    self.by_sign(z, faces[5], faces[4])?,
                ]
            }
            "cubesc" => {
                let (minus_x, minus_z) = (negate(self, x)?, negate(self, z)?);
                [
                    self.by_sign(x, z, minus_z)?,
                    x,
                    self.by_sign(z, minus_x, x)?,
                ]
            }
            "cubetc" => {
                let (minus_y, minus_z) = (negate(self, y)?, negate(self, z)?);
                [minus_y, self.by_sign(y, minus_z, z)?, minus_y]
            }
            _ => [x, y, z],
        };
        let off_z = self.float_select(y_major, on_y, on_x)?;
        let result = self.float_select(z_major, on_z, off_z)?;
        if kind != "cubema" {
            return Ok(result);
        }
        let double = self.fl(2.0);
        self.op(Op::FMul, ty, &[result, double])
    }
}
