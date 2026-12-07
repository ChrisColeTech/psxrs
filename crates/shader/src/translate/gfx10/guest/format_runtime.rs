//! The format of a V# read at run time (`buffer_format.rs`), as values: which layout its
//! number names, the components' places and the number format, chosen by the same table as the
//! draw's shapes (`BufferFormat`), and one component's conversion to what a register gets,
//! the same arithmetic as `component.rs` with the place and the number format as values.

use crate::constants::gfx10::{V_FORMAT_MASK, V_FORMAT_SHIFT};
use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL};
use crate::model::gfx10::BufferFormat;
use crate::model::{BinaryOp as Op, Domain, Error, UnaryOp, ValueId};
use crate::translate::Translator;

const EQUAL: u8 = super::super::COMPARE_EQUAL;
/// The bits of a dword.
const DWORD_BITS: u32 = 32;
/// `NumberFormat::code`: integers of 4 and 5, 6 a float, 0 to 3 norms and scaled numbers.
const KIND_UNORM: u32 = 0;
const KIND_SNORM: u32 = 1;
const KIND_USCALED: u32 = 2;
const KIND_SSCALED: u32 = 3;
const KIND_UINT: u32 = 4;
const KIND_FLOAT: u32 = 6;
/// The component widths a norm can have, and those a small float can.
const NORM_WIDTHS: [u32; 4] = [2, 8, 10, 16];
const FLOAT_WIDTHS: [u32; 3] = [16, 11, 10];

/// What a format number means, as values: the layout's bytes and component count, the number
/// format's code, and the first bit and width of each of the four components (0 and 32 where
/// the layout has fewer).
pub(super) struct Runtime {
    /// Whether the number names a layout at all.
    pub known: ValueId,
    pub bytes: ValueId,
    pub components: ValueId,
    pub kind: ValueId,
    first: [ValueId; 4],
    width: [ValueId; 4],
}

impl Translator<'_> {
    /// `if key == case { value }` for each case, else `default`.
    pub(super) fn pick(
        &mut self,
        key: ValueId,
        cases: &[(u32, ValueId)],
        default: ValueId,
    ) -> Result<ValueId, Error> {
        let mut found = default;
        for (case, value) in cases {
            let case = self.constant(*case)?;
            let here = self.compare_values(Domain::Unsigned, EQUAL, key, case)?;
            found = self.select(here, *value, found)?;
        }
        Ok(found)
    }

    /// The layout the format field of V# word 3 names.
    pub(super) fn runtime_format(&mut self, control: ValueId) -> Result<Runtime, Error> {
        let number = self.with(Op::ShiftRightLogical, control, V_FORMAT_SHIFT)?;
        let number = self.with(Op::And, number, V_FORMAT_MASK)?;
        let (zero, whole) = (self.constant(0)?, self.constant(DWORD_BITS)?);
        let mut found = Runtime {
            known: self.flag(false)?,
            bytes: zero,
            components: zero,
            kind: zero,
            first: [zero; 4],
            width: [whole; 4],
        };
        for layout in BufferFormat::layouts() {
            let place = self.with(Op::Subtract, number, layout.first)?;
            let count = self.constant(layout.count)?;
            let inside = self.compare_values(Domain::Unsigned, COMPARE_LESS, place, count)?;
            found.known = self.or(found.known, inside)?;
            let bits: u32 = layout.widths.iter().map(|width| u32::from(*width)).sum();
            let bytes = self.constant(bits / u8::BITS)?;
            found.bytes = self.select(inside, bytes, found.bytes)?;
            let components = self.constant(layout.widths.len() as u32)?;
            found.components = self.select(inside, components, found.components)?;
            let kind = self.with(Op::Add, place, layout.first_code)?;
            found.kind = self.select(inside, kind, found.kind)?;
            let mut below = 0;
            for component in 0..4 {
                let (first, width) = match layout.widths.get(component) {
                    Some(width) => (below, u32::from(*width)),
                    None => (0, DWORD_BITS),
                };
                below += width;
                let (first, width) = (self.constant(first)?, self.constant(width)?);
                found.first[component] = self.select(inside, first, found.first[component])?;
                found.width[component] = self.select(inside, width, found.width[component])?;
            }
        }
        Ok(found)
    }

    /// Whether the number format is an integer (a register's 1 is then 1, else 1.0).
    pub(super) fn integer_kind(&mut self, format: &Runtime) -> Result<ValueId, Error> {
        let kind = self.with(Op::Or, format.kind, 1)?;
        let integer = self.constant(KIND_UINT | 1)?;
        self.compare_values(Domain::Unsigned, EQUAL, kind, integer)
    }

    /// Component `component` of the element `words` holds, as the register gets it.
    pub(super) fn runtime_component(
        &mut self,
        words: &[ValueId; 4],
        format: &Runtime,
        component: usize,
    ) -> Result<ValueId, Error> {
        let (first, width) = (format.first[component], format.width[component]);
        let index = self.with(Op::ShiftRightLogical, first, DWORD_BITS.trailing_zeros())?;
        let numbered = (0..)
            .zip(words)
            .skip(1)
            .map(|(number, word)| (number, *word));
        let numbered: Vec<_> = numbered.collect();
        let word = self.pick(index, &numbered, words[0])?;
        let below = self.with(Op::And, first, DWORD_BITS - 1)?;
        let end = self.binary(Op::Add, below, width)?;
        let whole = self.constant(DWORD_BITS)?;
        let up = self.binary(Op::Subtract, whole, end)?;
        let down = self.binary(Op::Subtract, whole, width)?;
        let raised = self.binary(Op::ShiftLeft, word, up)?;
        let unsigned = self.binary(Op::ShiftRightLogical, raised, down)?;
        let signed = self.binary(Op::ShiftRightArithmetic, raised, down)?;
        let odd = self.with(Op::And, format.kind, 1)?;
        let zero = self.constant(0)?;
        let is_signed = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, odd, zero)?;
        let field = self.select(is_signed, signed, unsigned)?;
        let largest = |bits: u32| u32::MAX >> (u32::BITS - bits);
        let from_unsigned = self.unary(UnaryOp::UnsignedToFloat, unsigned)?;
        let from_signed = self.unary(UnaryOp::SignedToFloat, signed)?;
        let (mut unorm, mut snorm) = (from_unsigned, from_signed);
        for bits in NORM_WIDTHS {
            let here = self.constant(bits)?;
            let here = self.compare_values(Domain::Unsigned, EQUAL, width, here)?;
            let quotient = self.quotient(from_unsigned, largest(bits))?;
            unorm = self.select(here, quotient, unorm)?;
            // The lowest integer is -1 too.
            let most = largest(bits - 1);
            let held = self.with(Op::SignedMaximum, signed, most.wrapping_neg())?;
            let float = self.unary(UnaryOp::SignedToFloat, held)?;
            let quotient = self.quotient(float, most)?;
            snorm = self.select(here, quotient, snorm)?;
        }
        let mut float = unsigned;
        for bits in FLOAT_WIDTHS {
            let here = self.constant(bits)?;
            let here = self.compare_values(Domain::Unsigned, EQUAL, width, here)?;
            let small = self.small_float(unsigned, bits)?;
            float = self.select(here, small, float)?;
        }
        let cases = [
            (KIND_UNORM, unorm),
            (KIND_SNORM, snorm),
            (KIND_USCALED, from_unsigned),
            (KIND_SSCALED, from_signed),
            (KIND_FLOAT, float),
        ];
        self.pick(format.kind, &cases, field)
    }
}
