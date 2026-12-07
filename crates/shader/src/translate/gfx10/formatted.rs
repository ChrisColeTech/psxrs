//! `buffer_load_format_*`: one element of a buffer, in the format its V# names. The draw works
//! out the V#; the module is compiled for its shape, and reads the rest of it at run time.
//!
//! No alignment is assumed: the buffer, the stride and the offsets can each be any number of
//! bytes. A load that is out of range reads dword 0 of its binding and drops the result, so
//! it never depends on how a device treats an access outside a binding.

use super::COMPARE_EQUAL;
use crate::constants::gfx10::FIELD_BUFFER_SHAPE;
use crate::constants::{
    BUFFER_DESCRIPTOR_DWORDS, BYTE_TO_DWORD_SHIFT, COMPARE_LESS, COMPARE_NOT_EQUAL, DWORD_BYTES,
    FIELD_RESOURCE,
};
use crate::model::{
    BinaryOp as Op, ChannelSelect, Control, Domain, Error, FetchedWord, FormattedLoad, Instruction,
    Operand, RangeCheck, ValueId, ValueKind, ValueType,
};
use crate::translate::Translator;

const AT_MOST: u8 = COMPARE_LESS | COMPARE_EQUAL;
/// The bits of a byte address inside its dword, and how far left they are as bits.
const BYTE_MASK: u32 = 3;
const BYTE_TO_BIT_SHIFT: u32 = 3;

/// A load's address operands, as values.
struct Address {
    load: u32,
    index: ValueId,
    scalar: ValueId,
    offset: u32,
    bytes: u32,
}

impl Translator<'_> {
    fn fetched(&mut self, load: u32, word: FetchedWord) -> Result<ValueId, Error> {
        self.resource(ValueType::U32, ValueKind::FetchedWord { load, word })
    }

    /// Whether the whole element is in range (`RangeCheck`).
    fn in_range(&mut self, address: &Address, range: RangeCheck) -> Result<ValueId, Error> {
        let unsigned = Domain::Unsigned;
        let (zero, end) = (
            self.constant(0)?,
            self.constant(address.offset + address.bytes)?,
        );
        let records = self.fetched(address.load, FetchedWord::Records)?;
        match range {
            RangeCheck::Structured => {
                let stride = self.fetched(address.load, FetchedWord::Stride)?;
                let record = self.compare_values(unsigned, COMPARE_LESS, address.index, records)?;
                let inside = self.compare_values(unsigned, AT_MOST, end, stride)?;
                self.and(record, inside)
            }
            RangeCheck::Index => {
                self.compare_values(unsigned, COMPARE_LESS, address.index, records)
            }
            RangeCheck::NotEmpty => self.compare_values(unsigned, COMPARE_NOT_EQUAL, records, zero),
            RangeCheck::Raw => {
                let starts = self.compare_values(unsigned, AT_MOST, address.scalar, records)?;
                let room = self.binary(Op::Subtract, records, address.scalar)?;
                let fits = self.compare_values(unsigned, AT_MOST, end, room)?;
                self.and(starts, fits)
            }
        }
    }

    /// The element's dwords, wherever it starts in memory. Bits past its end are not defined.
    fn element(
        &mut self,
        address: &Address,
        buffer: ValueId,
        in_range: ValueId,
    ) -> Result<Vec<ValueId>, Error> {
        let start = self.fetched(address.load, FetchedWord::Start)?;
        let stride = self.fetched(address.load, FetchedWord::Stride)?;
        let record = self.binary(Op::Multiply, address.index, stride)?;
        let inside = self.with(Op::Add, address.scalar, address.offset)?;
        let first = self.binary(Op::Add, record, inside)?;
        let first = self.binary(Op::Add, start, first)?;
        let byte = self.with(Op::And, first, BYTE_MASK)?;
        let shift = self.with(Op::ShiftLeft, byte, BYTE_TO_BIT_SHIFT)?;
        let first = self.with(Op::ShiftRightLogical, first, BYTE_TO_DWORD_SHIFT)?;
        let zero = self.constant(0)?;
        let mut words = Vec::new();
        let dword_bytes = DWORD_BYTES as u32;
        for number in 0..address.bytes.div_ceil(dword_bytes) {
            let low = self.with(Op::Add, first, number)?;
            let next = self.with(Op::Add, low, 1)?;
            // The next dword is only read when a part of the element is in it.
            let left = (address.bytes - number * dword_bytes).min(dword_bytes);
            let last_whole = self.constant(dword_bytes - left)?;
            let fits = self.compare_values(Domain::Unsigned, AT_MOST, byte, last_whole)?;
            let high = self.select(fits, low, next)?;
            let mut halves = [low, high];
            for half in &mut halves {
                let dword = self.select(in_range, *half, zero)?;
                *half = self.word(ValueKind::BufferWord { buffer, dword })?;
            }
            words.push(self.joined(halves[0], halves[1], shift)?);
        }
        Ok(words)
    }

    /// `half` is `Some(high)` for a D16 load (`formatted_half.rs`): `high` for `_hi_x`.
    pub(super) fn load_format(
        &mut self,
        instruction: &Instruction,
        channels: u8,
        half: Option<bool>,
    ) -> Result<(), Error> {
        let (
            Control::Buffer(control),
            Operand::Vgpr(data),
            [index, Operand::Sgpr(resource), scalar, _],
        ) = (
            instruction.control,
            instruction.destination,
            instruction.sources,
        )
        else {
            return Err(self.untranslated(instruction));
        };
        // A loop body's passes number its loads again from where they started: the restore
        // cuts `formatted` back (`iterate/snapshot.rs`).
        let load = u32::try_from(self.program.formatted.len())
            .map_err(|_| Error::InvalidIr("formatted loads exceed u32".into()))?;
        if self.descriptor_is_loaded(instruction, resource)? {
            if half.is_some() {
                let reason = "a D16 formatted load through a V# loaded at run time has no rule";
                return Err(self.error(instruction, FIELD_RESOURCE, reason));
            }
            let refused = Error::InvalidIr("a V# the draw can't know".into());
            return self.loaded_format(instruction, (control, data, channels), refused);
        }
        let shape = self.binary.registers.buffer_shapes.get(load as usize);
        let Some(shape) = shape.copied() else {
            let reason = format!("the V# shape of formatted load {load} was not supplied");
            return Err(self.error(instruction, FIELD_BUFFER_SHAPE, reason));
        };
        let mut descriptor = [ValueId(0); BUFFER_DESCRIPTOR_DWORDS];
        for (register, slot) in (resource..).zip(&mut descriptor) {
            *slot = self.read(instruction, Operand::Sgpr(register))?;
        }
        let format = shape.format()?;
        let scalar = self.read(instruction, scalar)?;
        // The draw works the V# and the scalar offset out on the CPU (`FetchPlan`): in a loop,
        // they may not change from turn to turn.
        if !self.frames.is_empty()
            && self.uses_loop_variables(descriptor.iter().copied().chain([scalar]))?
        {
            let reason = "a formatted load whose V# or offset changes in its loop has no rule";
            return Err(self.error(instruction, FIELD_RESOURCE, reason));
        }
        let address = Address {
            load,
            index: self.read(instruction, index)?,
            scalar,
            offset: u32::from(control.offset),
            bytes: format.bytes(),
        };
        self.program.formatted.push(FormattedLoad {
            descriptor,
            index: address.index,
            scalar_offset: address.scalar,
            offset: control.offset,
        });
        let kind = ValueKind::FetchedBuffer { load };
        let buffer = self.program.add_value(ValueType::Buffer, kind)?;
        let in_range = self.in_range(&address, shape.range())?;
        let words = self.element(&address, buffer, in_range)?;
        let (zero, one) = if half.is_some() {
            (
                self.half_constant(false, format)?,
                self.half_constant(true, format)?,
            )
        } else if format.number.is_integer() {
            (self.constant(0)?, self.constant(1)?)
        } else {
            (self.constant(0)?, self.constant(1.0_f32.to_bits())?)
        };
        let mut values = Vec::new();
        for channel in 0..channels {
            // Out of range, only what comes from memory becomes 0.
            let value = match shape.channel(channel, format) {
                ChannelSelect::Zero => zero,
                ChannelSelect::One => one,
                ChannelSelect::Component(component) => {
                    let value = match half {
                        Some(_) => self.half_channel(instruction, &words, format, component)?,
                        None => self.component(&words, format, component)?,
                    };
                    self.select(in_range, value, zero)?
                }
            };
            values.push(value);
        }
        match half {
            None => {
                for (channel, value) in (0..).zip(values) {
                    let register = Operand::Vgpr(data.wrapping_add(channel));
                    self.write(instruction, register, value)?;
                }
                Ok(())
            }
            Some(high) => self.write_halves(instruction, data, &values, high),
        }
    }
}
