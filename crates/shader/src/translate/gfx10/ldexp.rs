//! `v_ldexp_f32` (the first source times two to the power of the second, a signed integer)
//! and `v_cvt_rpi_i32_f32` (the floor of the source plus one half, as a signed integer).
//!
//! `ldexp`: a power of two in the range of a normal float (-126 to 127) is a float of its own,
//! so a multiplication by it rounds once, as the product the ISA text means does. An exponent
//! outside it is taken in two steps, the in-range part second and the rest first (each clamped
//! to that range): a total of 254 more or less than that saturates, which differs from the
//! exact product only for a denormal first source scaled up by more than 254 (assumption: no
//! GTA VI program does; no measurement). The result's modifiers (output scale, clamp) apply to
//! it as to any float result.
//!
//! `rpi`: the floor plus one where the part below it is at least one half, which is the floor
//! of the exact sum (the float sum would round up the largest float below 0.5). NaN gives what
//! `v_cvt_flr_i32_f32` gives. (ISA text: `D.i = (int)floor(S0.f + 0.5)`.)

use crate::model::{BinaryOp as Op, Domain, Error, Instruction, UnaryOp, ValueId};
use crate::translate::Translator;

const LEAST_EXPONENT: u32 = (-126_i32).cast_unsigned();
const MOST_EXPONENT: u32 = 127;
const EXPONENT_BIAS: u32 = 127;
const FRACTION_BITS: u32 = 23;
/// A compare outcome mask: equal or greater.
const AT_LEAST: u8 = 0b110;
const HALF: u32 = 0x3f00_0000;

impl Translator<'_> {
    /// The float 2^`exponent` for an exponent in -126 to 127.
    fn power_of_two(&mut self, exponent: ValueId) -> Result<ValueId, Error> {
        let biased = self.with(Op::Add, exponent, EXPONENT_BIAS)?;
        self.with(Op::ShiftLeft, biased, FRACTION_BITS)
    }

    fn clamped_exponent(&mut self, exponent: ValueId) -> Result<ValueId, Error> {
        let least = self.constant(LEAST_EXPONENT)?;
        let most = self.constant(MOST_EXPONENT)?;
        let above = self.binary(Op::SignedMaximum, exponent, least)?;
        self.binary(Op::SignedMinimum, above, most)
    }

    pub(in crate::translate::gfx10) fn ldexp(
        &mut self,
        instruction: &Instruction,
    ) -> Result<(), Error> {
        let value = self.source(instruction, 0, true)?;
        let exponent = self.source(instruction, 1, false)?;
        // The exponent in range goes second, the rest first: when the rest is not 0 the final
        // result is below a normal float's range or above it, so the first product is exact
        // wherever the result is not 0 or infinity, and the second rounds once.
        let second = self.clamped_exponent(exponent)?;
        let rest = self.binary(Op::Subtract, exponent, second)?;
        let first = self.clamped_exponent(rest)?;
        let (first, second) = (self.power_of_two(first)?, self.power_of_two(second)?);
        let partial = self.binary(Op::FloatMultiply, value, first)?;
        let result = self.binary(Op::FloatMultiply, partial, second)?;
        let result = self.modified(instruction, true, result)?;
        self.write(instruction, instruction.destination, result)
    }

    pub(in crate::translate::gfx10) fn round_to_signed(
        &mut self,
        instruction: &Instruction,
    ) -> Result<(), Error> {
        let x = self.source(instruction, 0, true)?;
        let floor = self.unary(UnaryOp::Floor, x)?;
        let part = self.binary(Op::FloatSubtract, x, floor)?;
        let half = self.constant(HALF)?;
        let up = self.compare_values(Domain::Float, AT_LEAST, part, half)?;
        let number = self.floor_to_signed(x)?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let step = self.select(up, one, zero)?;
        let result = self.binary(Op::Add, number, step)?;
        let result = self.modified(instruction, false, result)?;
        self.write(instruction, instruction.destination, result)
    }
}
