//! The small `u64`/`u32`/`i32` operations and the VGPR-pair conversions the binary64 helpers
//! are written in. Keeping them together leaves the algorithms readable.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::model::Error;

impl Emitter<'_> {
    pub(super) fn k64(&mut self, value: u64) -> Word {
        if let Some(found) = self.u64_constants.get(&value) {
            return *found;
        }
        let ty = self.ty.u64;
        let id = self.b.constant_bit64(ty, value);
        self.u64_constants.insert(value, id);
        id
    }

    pub(super) fn i32k(&mut self, value: i32) -> Word {
        let ty = self.ty.i32;
        self.constant(ty, value as u32)
    }

    pub(super) fn u64op(&mut self, op: Op, args: &[Word]) -> Result<Word, Error> {
        let ty = self.ty.u64;
        self.op(op, ty, args)
    }

    pub(super) fn u64add(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        self.u64op(Op::IAdd, &[a, b])
    }

    pub(super) fn u64sub(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        self.u64op(Op::ISub, &[a, b])
    }

    pub(super) fn u64and(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        self.u64op(Op::BitwiseAnd, &[a, b])
    }

    pub(super) fn u64or(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        self.u64op(Op::BitwiseOr, &[a, b])
    }

    pub(super) fn u64xor(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        self.u64op(Op::BitwiseXor, &[a, b])
    }

    pub(super) fn u64mul(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        self.u64op(Op::IMul, &[a, b])
    }

    pub(super) fn u64shift(&mut self, op: Op, base: Word, amount: Word) -> Result<Word, Error> {
        self.u64op(op, &[base, amount])
    }

    pub(super) fn u64sel(&mut self, pick: Word, yes: Word, no: Word) -> Result<Word, Error> {
        self.u64op(Op::Select, &[pick, yes, no])
    }

    pub(super) fn i32sel(&mut self, pick: Word, yes: Word, no: Word) -> Result<Word, Error> {
        let ty = self.ty.i32;
        self.op(Op::Select, ty, &[pick, yes, no])
    }

    pub(super) fn u64_of_u32(&mut self, value: Word) -> Result<Word, Error> {
        let ty = self.ty.u64;
        self.op(Op::UConvert, ty, &[value])
    }

    pub(super) fn u64_of_i32(&mut self, value: Word) -> Result<Word, Error> {
        let ty = self.ty.u64;
        self.op(Op::SConvert, ty, &[value])
    }

    pub(super) fn u32_of_u64(&mut self, value: Word) -> Result<Word, Error> {
        let ty = self.ty.u32;
        self.op(Op::UConvert, ty, &[value])
    }

    pub(super) fn i32_of_u32(&mut self, value: Word) -> Result<Word, Error> {
        let ty = self.ty.i32;
        self.op(Op::Bitcast, ty, &[value])
    }

    pub(super) fn bool_sel(&mut self, pick: Word, yes: Word, no: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::Select, ty, &[pick, yes, no])
    }

    pub(super) fn bool_or(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::LogicalOr, ty, &[a, b])
    }

    pub(super) fn bool_and(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::LogicalAnd, ty, &[a, b])
    }

    pub(super) fn eq64(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::IEqual, ty, &[a, b])
    }

    pub(super) fn ult64(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::ULessThan, ty, &[a, b])
    }

    pub(super) fn ugt64(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::UGreaterThan, ty, &[a, b])
    }

    pub(super) fn uge64(&mut self, a: Word, b: Word) -> Result<Word, Error> {
        let ty = self.ty.bool;
        self.op(Op::UGreaterThanEqual, ty, &[a, b])
    }

    pub(super) fn nonzero64(&mut self, a: Word) -> Result<Word, Error> {
        let zero = self.k64(0);
        let is_zero = self.eq64(a, zero)?;
        let ty = self.ty.bool;
        self.op(Op::LogicalNot, ty, &[is_zero])
    }

    /// The `f64` in a VGPR pair as its 64 bits.
    pub(super) fn bin64(&mut self, (low, high): (Word, Word)) -> Result<Word, Error> {
        let vector = self.ty.uvec2;
        let pair = self.op(Op::CompositeConstruct, vector, &[low, high])?;
        self.u64op(Op::Bitcast, &[pair])
    }

    /// A 64-bit value's two words.
    pub(super) fn pair64(&mut self, value: Word) -> Result<(Word, Word), Error> {
        let vector = self.ty.uvec2;
        let pair = self.op(Op::Bitcast, vector, &[value])?;
        let low = self
            .b
            .composite_extract(self.ty.u32, None, pair, [0])
            .map_err(super::core::spirv_error)?;
        let high = self
            .b
            .composite_extract(self.ty.u32, None, pair, [1])
            .map_err(super::core::spirv_error)?;
        Ok((low, high))
    }
}
