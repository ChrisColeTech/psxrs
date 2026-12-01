//! `v_med3_f32`, the same on gfx7 and gfx10.

use super::Translator;
use crate::constants::COMPARE_UNORDERED_BIT;
use crate::model::{BinaryOp as Op, Domain, Error, ValueId};

impl Translator<'_> {
    pub(super) fn is_nan(&mut self, value: ValueId) -> Result<ValueId, Error> {
        self.compare_values(Domain::Float, COMPARE_UNORDERED_BIT, value, value)
    }

    /// The middle of three, max(min(a, b), min(max(a, b), c)), or the smallest number when
    /// any is NaN.
    pub(super) fn median(&mut self, [a, b, c]: [ValueId; 3]) -> Result<ValueId, Error> {
        let low = self.binary(Op::FloatMinimum, a, b)?;
        let high = self.binary(Op::FloatMaximum, a, b)?;
        let capped = self.binary(Op::FloatMinimum, high, c)?;
        let median = self.binary(Op::FloatMaximum, low, capped)?;
        let smallest = self.binary(Op::FloatMinimum, low, c)?;
        let (first, second, third) = (self.is_nan(a)?, self.is_nan(b)?, self.is_nan(c)?);
        let any = self.or(first, second)?;
        let any = self.or(any, third)?;
        self.select(any, smallest, median)
    }
}
