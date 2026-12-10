//! The packed data formats in typed loads (`format_io.rs`). 10_11_11 and 11_11_10 hold x in
//! bits 0-10, y in 11-21 and z in 22-31; 2_10_10_10 and 10_10_10_2 hold x, y and z in ten
//! bits each from bit 0 and w in bits 30-31 (reference-matched: shadPS4 reads each pair as
//! one layout, `video_core/amdgpu/pixel_format.h` `RemapDataFormat`, and
//! `backend/spirv/emit_spirv_bitwise_conversion.cpp:189-195`). A float component of 11 or 10
//! bits is an unsigned float: five exponent bits (bias 15), the rest mantissa.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::formats::Format;
use crate::model::Error;

/// The data formats of each layout.
const TEN_ELEVEN: [u32; 2] = [6, 7];
const TWO_TEN: [u32; 2] = [8, 9];
/// Each component's first bit and width in each layout.
const TEN_ELEVEN_FIELDS: [(u32, u32); 4] = [(0, 11), (11, 11), (22, 10), (0, 0)];
const TWO_TEN_FIELDS: [(u32, u32); 4] = [(0, 10), (10, 10), (20, 10), (30, 2)];
/// An unsigned small float's exponent: its bits, its bias against f32's, its all-ones value.
const EXPONENT_BITS: u32 = 5;
const REBIAS: u32 = 127 - 15;
const EXPONENT_ALL: u32 = 31;

/// Where a component is: its dword of the element, its first bit and its width; and whether
/// it is an unsigned small float when its number format is float.
pub(super) struct Field {
    pub word: Word,
    pub bit: Word,
    pub width: Word,
    pub small_float: Word,
}

impl Emitter<'_> {
    fn either(&mut self, data: Word, formats: [u32; 2]) -> Result<Word, Error> {
        let (first, second) = (self.u(formats[0]), self.u(formats[1]));
        let first = self.test(Op::IEqual, data, first)?;
        let second = self.test(Op::IEqual, data, second)?;
        self.test(Op::LogicalOr, first, second)
    }

    /// Whether the data format is 10_11_11's layout, and whether 2_10_10_10's.
    pub(super) fn packed(&mut self, data: Word) -> Result<(Word, Word), Error> {
        Ok((self.either(data, TEN_ELEVEN)?, self.either(data, TWO_TEN)?))
    }

    /// Component `index`'s place and width.
    pub(super) fn component(&mut self, format: &Format, index: u32) -> Result<Field, Error> {
        let (word, bit) = self.component_at(format, index)?;
        let (ten, two) = self.packed(format.data)?;
        let ((ten_bit, ten_width), (two_bit, two_width)) = (
            TEN_ELEVEN_FIELDS[index as usize],
            TWO_TEN_FIELDS[index as usize],
        );
        let either = self.test(Op::LogicalOr, ten, two)?;
        let zero = self.u(0);
        let word = self.select(either, zero, word)?;
        let (ten_bit, two_bit) = (self.u(ten_bit), self.u(two_bit));
        let bit = self.select(two, two_bit, bit)?;
        let bit = self.select(ten, ten_bit, bit)?;
        let (ten_width, two_width) = (self.u(ten_width), self.u(two_width));
        let width = self.select(two, two_width, format.bits)?;
        let width = self.select(ten, ten_width, width)?;
        Ok(Field {
            word,
            bit,
            width,
            small_float: ten,
        })
    }

    /// The f32 bits of an unsigned float of `width` bits (11 or 10): a zero exponent is a
    /// denormal (`mantissa * 2^(-14 - mantissa bits)`), all ones infinity or NaN.
    pub(super) fn small_float(&mut self, field: Word, width: Word) -> Result<Word, Error> {
        let f32_ty = self.ty.f32;
        let (exponent_bits, one) = (self.u(EXPONENT_BITS), self.u(1));
        let mantissa_bits = self.uop(Op::ISub, width, exponent_bits)?;
        let exponent = self.uop(Op::ShiftRightLogical, field, mantissa_bits)?;
        let top = self.uop(Op::ShiftLeftLogical, one, mantissa_bits)?;
        let ones = self.uop(Op::ISub, top, one)?;
        let mantissa = self.uop(Op::BitwiseAnd, field, ones)?;
        let (rebias, twenty_three) = (self.u(REBIAS), self.u(23));
        let biased = self.uop(Op::IAdd, exponent, rebias)?;
        let biased = self.uop(Op::ShiftLeftLogical, biased, twenty_three)?;
        let shift = self.uop(Op::ISub, twenty_three, mantissa_bits)?;
        let fraction = self.uop(Op::ShiftLeftLogical, mantissa, shift)?;
        let normal = self.uop(Op::BitwiseOr, biased, fraction)?;
        // Six mantissa bits (11-bit floats) or five (10-bit).
        let six = self.u(6);
        let wide = self.test(Op::IEqual, mantissa_bits, six)?;
        let scale_wide = self.u(2f32.powi(-20).to_bits());
        let scale_narrow = self.u(2f32.powi(-19).to_bits());
        let scale = self.select(wide, scale_wide, scale_narrow)?;
        let scale = self.float_of(scale)?;
        let small = self.op(Op::ConvertUToF, f32_ty, &[mantissa])?;
        let small = self.op(Op::FMul, f32_ty, &[small, scale])?;
        let denormal = self.word_of(small)?;
        let (infinity, nan, all) = (
            self.u(0x7f80_0000),
            self.u(0x7fc0_0000),
            self.u(EXPONENT_ALL),
        );
        let zero = self.u(0);
        let no_mantissa = self.test(Op::IEqual, mantissa, zero)?;
        let special = self.select(no_mantissa, infinity, nan)?;
        let is_zero = self.test(Op::IEqual, exponent, zero)?;
        let is_all = self.test(Op::IEqual, exponent, all)?;
        let value = self.select(is_all, special, normal)?;
        self.select(is_zero, denormal, value)
    }

    /// SNORM_NZ (number format 6): `(2s + 1) / (2^n - 1)` of the signed field `signed`,
    /// `ones_f` being `2^n - 1` as a float, as a word. Reference-matched (M7.md: shadPS4
    /// `ir/reinterpret.h:81-86`), as the lane path's `narrow_load.rs` and the fetch path
    /// compute it; it was read as SNORM (W-4, docs/waves/W2c.md §6).
    pub(super) fn snorm_nz(&mut self, signed: Word, ones_f: Word) -> Result<Word, Error> {
        let (f32_ty, u32_ty) = (self.ty.f32, self.ty.u32);
        let one = self.u(1);
        let doubled = self.op(Op::ShiftLeftLogical, u32_ty, &[signed, one])?;
        let biased = self.op(Op::IAdd, u32_ty, &[doubled, one])?;
        let float = self.op(Op::ConvertSToF, f32_ty, &[biased])?;
        let value = self.op(Op::FDiv, f32_ty, &[float, ones_f])?;
        self.word_of(value)
    }
}
