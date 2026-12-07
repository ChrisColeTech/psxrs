//! `buffer_load_format_*` through a V# the program loads while it runs (a waterfall loop over
//! a table of V#s): the element's layout, its number format and the channel selects are the
//! V#'s own words, so the module works all of them out at run time (`format_runtime.rs`), where
//! a draw's V# has them fixed in the module (`formatted.rs`). Reference-matched like
//! `buffer_typed.rs` (rps5e `interp/buffer.rs`): the range check is all or nothing over the
//! element (the V#'s `OOB_SELECT`), each part of the element is joined from the dwords holding
//! its first and its last byte, and an element in range whose 32-bit offset wraps has no rule.
//! The V#'s selects are those of `BufferShape::channel`: 0 and 1 are the constants (1.0 in a
//! float or norm format, 1 in an integer one), 4 to 7 a component, and one past the layout's
//! last starts again at its first; 2 and 3 are reserved. Only what comes from memory is 0
//! out of range. Shapes with no rule (`unruled`), a number with no layout and a reserved select
//! stop the run (`guest_map::UNRULED`).

use super::buffer::DWORD;
use crate::constants::gfx10::{V_SELECT_BITS, V_SELECT_MASK};
use crate::constants::{COMPARE_LESS, FIELD_RESOURCE};
use crate::model::{
    BinaryOp as Op, BufferControl, Domain, Error, Generation, Instruction, Operand, ShaderStage,
    ValueId,
};
use crate::translate::Translator;

const EQUAL: u8 = super::super::COMPARE_EQUAL;

/// The bits of a byte address inside its dword, and how far left they are as bits.
const BYTE_MASK: u32 = 3;
const BYTE_TO_BIT_SHIFT: u32 = 3;
/// A component select's values: 0, 1, the reserved 2 and 3, and the four components from 4.
const RESERVED_BITS: u32 = 6;
const RESERVED: u32 = 2;
const CONSTANT_ZERO: u32 = 0;
const CONSTANT_ONE: u32 = 1;
const ONE_FLOAT: u32 = 0x3f80_0000;
/// A component number is two bits; past the layout's last it starts again, at most three times.
const COMPONENT_BITS: u32 = 3;

impl Translator<'_> {
    /// Whether the V# in the four SGPRs from `resource` is one the draw can't know, which a
    /// gfx10 dispatch's lanes load while they run.
    pub(in crate::translate) fn descriptor_is_loaded(
        &mut self,
        instruction: &Instruction,
        resource: u8,
    ) -> Result<bool, Error> {
        let dispatch = self.binary.stage == ShaderStage::Compute;
        if !dispatch || self.binary.generation != Generation::Gfx10 {
            return Ok(false);
        }
        for register in resource..resource.saturating_add(4) {
            let word = self.read(instruction, Operand::Sgpr(register))?;
            if !self.draw_known(word) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `buffer_load_format_*` of `channels` channels into `data` on.
    pub(in crate::translate) fn loaded_format(
        &mut self,
        instruction: &Instruction,
        (control, data, channels): (BufferControl, u8, u8),
        half: Option<bool>,
    ) -> Result<(), Error> {
        if half.is_some() {
            let reason = "a D16 formatted load through a V# loaded at run time has no rule";
            return Err(self.error(instruction, FIELD_RESOURCE, reason));
        }
        let refused = Error::InvalidIr("a V# the draw can't know".into());
        let access = self.loaded_access(instruction, control, refused)?;
        let [_, _, _, control_word] = access.words;
        let format = self.runtime_format(control_word)?;
        let inside = self.in_range_for(&access, access.offset, format.bytes)?;
        let mut unruled = self.unruled(&access, false)?;
        let unknown = self.not(format.known)?;
        unruled = self.or(unruled, unknown)?;
        // An element whose 32-bit offset wraps inside it has no rule either.
        let one = self.constant(1)?;
        let spare = self.binary(Op::Subtract, format.bytes, one)?;
        let last = self.binary(Op::Add, access.relative, spare)?;
        let wraps = self.compare_values(Domain::Unsigned, COMPARE_LESS, last, access.relative)?;
        let wraps = self.and(wraps, inside)?;
        unruled = self.or(unruled, wraps)?;
        let mut selects = Vec::new();
        for channel in 0..u32::from(channels) {
            let select = self.with(Op::ShiftRightLogical, control_word, channel * V_SELECT_BITS)?;
            let select = self.with(Op::And, select, V_SELECT_MASK)?;
            let reserved = self.with(Op::And, select, RESERVED_BITS)?;
            let two = self.constant(RESERVED)?;
            let reserved = self.compare_values(Domain::Unsigned, EQUAL, reserved, two)?;
            unruled = self.or(unruled, reserved)?;
            selects.push(select);
        }
        let words = self.element_words(&access, &format, inside, unruled)?;
        let mut components = Vec::new();
        for component in 0..4 {
            components.push(self.runtime_component(&words, &format, component)?);
        }
        let zero = self.constant(0)?;
        let integer = self.integer_kind(&format)?;
        let (small, float) = (self.constant(1)?, self.constant(ONE_FLOAT)?);
        let one = self.select(integer, small, float)?;
        let mut values = Vec::new();
        for select in selects {
            // A component past the layout's last starts again at its first.
            let mut number = self.with(Op::And, select, COMPONENT_BITS)?;
            for _ in 0..COMPONENT_BITS {
                let past = self.compare_values(
                    Domain::Unsigned,
                    super::buffer::AT_MOST,
                    format.components,
                    number,
                )?;
                let fewer = self.binary(Op::Subtract, number, format.components)?;
                number = self.select(past, fewer, number)?;
            }
            let numbered = (0..).zip(&components).skip(1);
            let numbered: Vec<_> = numbered.map(|(at, value)| (at, *value)).collect();
            let value = self.pick(number, &numbered, components[0])?;
            let value = self.select(inside, value, zero)?;
            let value = self.pick(select, &[(CONSTANT_ZERO, zero), (CONSTANT_ONE, one)], value)?;
            values.push(value);
        }
        for (channel, value) in (0..).zip(values) {
            self.write(
                instruction,
                Operand::Vgpr(data.wrapping_add(channel)),
                value,
            )?;
        }
        Ok(())
    }

    /// The element's four dwords, each joined from the two it lies in; a dword past its end
    /// reads nothing (0).
    fn element_words(
        &mut self,
        access: &super::buffer_vector::Access,
        format: &super::format_runtime::Runtime,
        inside: ValueId,
        unruled: ValueId,
    ) -> Result<[ValueId; 4], Error> {
        let (one, four) = (self.constant(1)?, self.constant(DWORD)?);
        let mut reads = Vec::new();
        let mut shifts = Vec::new();
        for part in 0..4 {
            let start = self.constant(part * DWORD)?;
            let present =
                self.compare_values(Domain::Unsigned, COMPARE_LESS, start, format.bytes)?;
            let inside = self.and(inside, present)?;
            let left = self.binary(Op::Subtract, format.bytes, start)?;
            let short = self.compare_values(Domain::Unsigned, COMPARE_LESS, left, four)?;
            let count = self.select(short, left, four)?;
            let byte = self.with(Op::Add, access.relative, part * DWORD)?;
            let [low, _] = self.plus(access.base, byte)?;
            let inside_dword = self.with(Op::And, low, BYTE_MASK)?;
            shifts.push(self.with(Op::ShiftLeft, inside_dword, BYTE_TO_BIT_SHIFT)?);
            reads.push((self.dword_of(access.base, byte)?, inside));
            let spare = self.binary(Op::Subtract, count, one)?;
            let last = self.binary(Op::Add, byte, spare)?;
            reads.push((self.dword_of(access.base, last)?, inside));
        }
        let loaded = self.guest_reads(reads, unruled)?;
        let mut words = [self.constant(0)?; 4];
        for ((word, pair), shift) in words.iter_mut().zip(loaded.chunks(2)).zip(shifts) {
            *word = self.joined(pair[0], pair[1], shift)?;
        }
        Ok(words)
    }
}
