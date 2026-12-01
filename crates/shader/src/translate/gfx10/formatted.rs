//! `buffer_load_format_*`: one element of a buffer, in the format its V# names. No alignment
//! is assumed: the buffer, the stride and the offsets can each be any number of bytes.

use super::buffer_address::{AT_MOST, Address, Opened};
use crate::constants::{BYTE_TO_DWORD_SHIFT, DWORD_BYTES};
use crate::model::{
    BinaryOp as Op, BufferElement, ChannelSelect, Domain, Error, FetchedWord, Instruction, Operand,
    ValueId, ValueKind,
};
use crate::translate::Translator;

/// The bits of a byte address inside its dword, and how far left they are as bits.
const BYTE_MASK: u32 = 3;
const BYTE_TO_BIT_SHIFT: u32 = 3;

/// Where an element's first byte is in its binding.
pub(super) struct FirstByte {
    pub dword: ValueId,
    pub byte: ValueId,
    /// `byte` in bits.
    pub shift: ValueId,
}

impl Translator<'_> {
    pub(super) fn first_byte(&mut self, address: &Address) -> Result<FirstByte, Error> {
        let start = self.fetched(address.load, FetchedWord::Start)?;
        let offset = self.buffer_offset(address)?;
        let first = self.binary(Op::Add, start, offset)?;
        let byte = self.with(Op::And, first, BYTE_MASK)?;
        Ok(FirstByte {
            shift: self.with(Op::ShiftLeft, byte, BYTE_TO_BIT_SHIFT)?,
            dword: self.with(Op::ShiftRightLogical, first, BYTE_TO_DWORD_SHIFT)?,
            byte,
        })
    }

    /// The element's dwords, wherever it starts in memory. Bits past its end are not defined.
    fn element(
        &mut self,
        address: &Address,
        buffer: ValueId,
        in_range: ValueId,
    ) -> Result<Vec<ValueId>, Error> {
        let FirstByte { dword, byte, shift } = self.first_byte(address)?;
        let zero = self.constant(0)?;
        let mut words = Vec::new();
        let dword_bytes = DWORD_BYTES as u32;
        for number in 0..address.bytes.div_ceil(dword_bytes) {
            let low = self.with(Op::Add, dword, number)?;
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

    pub(super) fn formatted_load(
        &mut self,
        instruction: &Instruction,
        channels: u8,
    ) -> Result<(), Error> {
        let opened = self.open_buffer(instruction, BufferElement::Formatted, false)?;
        let Opened {
            address,
            buffer,
            shape,
            data,
        } = opened;
        let format = shape.format()?;
        let in_range = self.in_range(&address, shape.range())?;
        let words = self.element(&address, buffer, in_range)?;
        let (zero, one) = if format.number.is_integer() {
            (self.constant(0)?, self.constant(1)?)
        } else {
            (self.constant(0)?, self.constant(1.0_f32.to_bits())?)
        };
        for channel in 0..channels {
            // Out of range, only what comes from memory becomes 0.
            let value = match shape.channel(channel, format) {
                ChannelSelect::Zero => zero,
                ChannelSelect::One => one,
                ChannelSelect::Component(component) => {
                    let value = self.component(&words, format, component)?;
                    self.select(in_range, value, zero)?
                }
            };
            let register = Operand::Vgpr(data.wrapping_add(channel));
            self.write(instruction, register, value)?;
        }
        Ok(())
    }
}
