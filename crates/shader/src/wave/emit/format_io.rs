//! Typed loads and stores (`formats.rs`): a component's bits are converted by its number
//! format both ways. A store writes its components and leaves the element's others as were.

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use super::buffer::Place;
use super::formats::Format;
use super::packed::Field;
use crate::constants::wave::{
    NUMBER_SINT as SINT, NUMBER_SNORM as SNORM, NUMBER_SNORM_NZ as SNORM_NZ,
    NUMBER_SSCALED as SSCALED, NUMBER_UINT as UINT, NUMBER_UNORM as UNORM,
    NUMBER_USCALED as USCALED,
};
use crate::model::Error;

impl Emitter<'_> {
    /// All ones in a component's `bits`, and the largest positive signed value.
    fn limits(&mut self, bits: Word) -> Result<(Word, Word), Error> {
        let (one, thirty_two, all) = (self.u(1), self.u(32), self.u(u32::MAX));
        let shifted = self.uop(Op::ShiftLeftLogical, one, bits)?;
        let ones = self.uop(Op::ISub, shifted, one)?;
        let whole = self.test(Op::IEqual, bits, thirty_two)?;
        let ones = self.select(whole, all, ones)?;
        let half = self.uop(Op::ShiftRightLogical, ones, one)?;
        Ok((ones, half))
    }

    fn chosen(
        &mut self,
        number: Word,
        cases: &[(u32, Word)],
        otherwise: Word,
    ) -> Result<Word, Error> {
        let mut found = otherwise;
        for (which, value) in cases {
            let which = self.u(*which);
            let here = self.test(Op::IEqual, number, which)?;
            found = self.select(here, *value, found)?;
        }
        Ok(found)
    }

    pub(super) fn format_load(
        &mut self,
        place: &Place,
        format: &Format,
        components: u32,
    ) -> Result<(), Error> {
        let words = self.element(place, format)?;
        let (f32_ty, u32_ty) = (self.ty.f32, self.ty.u32);
        let (zero, one_f, one_i) = (self.u(0), self.u(1.0f32.to_bits()), self.u(1));
        let integer = [(UINT, one_i), (SINT, one_i)];
        let one = self.chosen(format.number, &integer, one_f)?;
        let mut values = [0; 4];
        for (index, slot) in (0..).zip(values.iter_mut()) {
            let Field {
                word: at,
                bit,
                width,
                small_float,
            } = self.component(format, index)?;
            let (ones, half) = self.limits(width)?;
            let (ones_f, half_f) = (
                self.op(Op::ConvertUToF, f32_ty, &[ones])?,
                self.op(Op::ConvertUToF, f32_ty, &[half])?,
            );
            let word = self.pick(&words, at)?;
            let field = self.op(Op::BitFieldUExtract, u32_ty, &[word, bit, width])?;
            let signed = self.op(Op::BitFieldSExtract, u32_ty, &[word, bit, width])?;
            let unsigned_f = self.op(Op::ConvertUToF, f32_ty, &[field])?;
            let signed_f = self.op(Op::ConvertSToF, f32_ty, &[signed])?;
            let unorm = self.op(Op::FDiv, f32_ty, &[unsigned_f, ones_f])?;
            let snorm = self.op(Op::FDiv, f32_ty, &[signed_f, half_f])?;
            let floor = self.fl(-1.0);
            let snorm = self.ext(GLOp::NMax, f32_ty, &[snorm, floor])?;
            let vector = self.b.type_vector(f32_ty, 2);
            let halves = self.ext(GLOp::UnpackHalf2x16, vector, &[field])?;
            let low = self.b.composite_extract(f32_ty, None, halves, [0]);
            let low = self.word_of(low.map_err(super::core::spirv_error)?)?;
            let sixteen = self.u(16);
            let is_half = self.test(Op::IEqual, width, sixteen)?;
            let float = self.select(is_half, low, field)?;
            let small = self.small_float(field, width)?;
            let float = self.select(small_float, small, float)?;
            let cases = [
                (UNORM, self.word_of(unorm)?),
                (SNORM, self.word_of(snorm)?),
                (USCALED, self.word_of(unsigned_f)?),
                (SSCALED, self.word_of(signed_f)?),
                (UINT, field),
                (SINT, signed),
                (SNORM_NZ, self.snorm_nz(signed, ones_f)?),
            ];
            let value = self.chosen(format.number, &cases, float)?;
            let missing = if index == 3 { one } else { zero };
            let index = self.u(index);
            let present = self.test(Op::ULessThan, index, format.count)?;
            *slot = self.select(present, value, missing)?;
        }
        let data = self.instruction().destination;
        for output in 0..components {
            let (offset, width) = (self.u(output * 3), self.u(3));
            let select = self.op(Op::BitFieldUExtract, u32_ty, &[place.word3, offset, width])?;
            let four = self.u(4);
            let from = self.uop(Op::ISub, select, four)?;
            let picked = self.pick(&values, from)?;
            let named = self.test(Op::UGreaterThanEqual, select, four)?;
            let is_one = self.test(Op::IEqual, select, one_i)?;
            let constant = self.select(is_one, one, zero)?;
            let value = self.select(named, picked, constant)?;
            let active = self.active()?;
            self.write_lane(self.next_operand(data, output as u8)?, value, active)?;
        }
        Ok(())
    }

    pub(super) fn format_store(
        &mut self,
        place: &Place,
        format: &Format,
        components: u32,
    ) -> Result<(), Error> {
        let (f32_ty, u32_ty) = (self.ty.f32, self.ty.u32);
        let (ones, half) = self.limits(format.bits)?;
        let (ones_f, half_f) = (
            self.op(Op::ConvertUToF, f32_ty, &[ones])?,
            self.op(Op::ConvertUToF, f32_ty, &[half])?,
        );
        let zero = self.u(0);
        let (mut data, mut masks) = ([zero; 4], [zero; 4]);
        let source = self.instruction().destination;
        for index in 0..components {
            let word = self.read(self.next_operand(source, index as u8)?)?;
            let value = self.float_of(word)?;
            let (low, high, nothing) = (self.fl(-1.0), self.fl(1.0), self.fl(0.0));
            let unit = self.ext(GLOp::FClamp, f32_ty, &[value, nothing, high])?;
            let unit = self.op(Op::FMul, f32_ty, &[unit, ones_f])?;
            let unit = self.ext(GLOp::RoundEven, f32_ty, &[unit])?;
            let signed = self.ext(GLOp::FClamp, f32_ty, &[value, low, high])?;
            let signed = self.op(Op::FMul, f32_ty, &[signed, half_f])?;
            let signed = self.ext(GLOp::RoundEven, f32_ty, &[signed])?;
            let vector = self.b.type_vector(f32_ty, 2);
            let pair = self.op(Op::CompositeConstruct, vector, &[value, nothing])?;
            let halved = self.ext(GLOp::PackHalf2x16, u32_ty, &[pair])?;
            let sixteen = self.u(16);
            let is_half = self.test(Op::IEqual, format.bits, sixteen)?;
            let float = self.select(is_half, halved, word)?;
            let cases = [
                (UNORM, self.op(Op::ConvertFToU, u32_ty, &[unit])?),
                (SNORM, self.op(Op::ConvertFToS, u32_ty, &[signed])?),
                (USCALED, self.op(Op::ConvertFToU, u32_ty, &[value])?),
                (SSCALED, self.op(Op::ConvertFToS, u32_ty, &[value])?),
                (UINT, word),
                (SINT, word),
                (SNORM_NZ, self.op(Op::ConvertFToS, u32_ty, &[signed])?),
            ];
            let field = self.chosen(format.number, &cases, float)?;
            let field = self.uop(Op::BitwiseAnd, field, ones)?;
            let (at, bit) = self.component_at(format, index)?;
            let field = self.uop(Op::ShiftLeftLogical, field, bit)?;
            let mask = self.uop(Op::ShiftLeftLogical, ones, bit)?;
            let at_index = self.u(index);
            let present = self.test(Op::ULessThan, at_index, format.count)?;
            for word in 0..4u32 {
                let here = self.u(word);
                let here = self.test(Op::IEqual, at, here)?;
                let here = self.test(Op::LogicalAnd, here, present)?;
                let (add, cover) = (
                    self.select(here, field, zero)?,
                    self.select(here, mask, zero)?,
                );
                data[word as usize] = self.uop(Op::BitwiseOr, data[word as usize], add)?;
                masks[word as usize] = self.uop(Op::BitwiseOr, masks[word as usize], cover)?;
            }
        }
        let active = self.active()?;
        self.ordered(place.address.0, components * 4, active, |emitter, keep| {
            for (word, (value, mask)) in (0..).zip(data.into_iter().zip(masks)) {
                let inside = emitter.inside(place, word * 4)?;
                let writes = emitter.test(Op::LogicalAnd, keep, inside)?;
                let address = emitter.add_bytes(place.address, word * 4)?;
                let all = emitter.u(u32::MAX);
                let full = emitter.test(Op::IEqual, mask, all)?;
                let some = emitter.nonzero(mask)?;
                let partial = emitter.not(full)?;
                let partial = emitter.test(Op::LogicalAnd, partial, some)?;
                let (whole, part) = (
                    emitter.test(Op::LogicalAnd, writes, full)?,
                    emitter.test(Op::LogicalAnd, writes, partial)?,
                );
                emitter.guest_store(address, value, whole)?;
                let kept = emitter.op(Op::Not, emitter.ty.u32, &[mask])?;
                emitter.guest_atomic(Op::AtomicAnd, address, (kept, None), part)?;
                emitter.guest_atomic(Op::AtomicOr, address, (value, None), part)?;
            }
            Ok(())
        })
    }
}
