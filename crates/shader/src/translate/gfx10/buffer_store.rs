//! Formatted stores, and loads and stores of dwords. A formatted store doesn't use the V#'s
//! component selects: register component 0 is the format's component 0, and so on. The
//! format's components that the instruction doesn't have are stored as 0.

use super::buffer_address::{Address, Opened};
use super::formatted::FirstByte;
use crate::constants::{BYTE_TO_DWORD_SHIFT, DWORD_BYTES, SHIFT_MASK};
use crate::model::{
    BinaryOp as Op, BufferElement, Error, FetchedWord, Instruction, Operand, Operation, ValueId,
    ValueKind,
};
use crate::translate::Translator;

/// Drops the bits of a byte offset inside its dword.
const DWORD_MASK: u32 = !3;
/// A byte offset inside a dword can be 3, so this many more bytes can be in the last dword.
const LAST_BYTE: u32 = 3;

impl Translator<'_> {
    /// The dword an access of one dword is in. The low two bits of its offset from the V#'s
    /// address don't count, and that address is a whole dword's.
    fn whole_dword(&mut self, address: &Address) -> Result<ValueId, Error> {
        let offset = self.buffer_offset(address)?;
        let whole = self.with(Op::And, offset, DWORD_MASK)?;
        let start = self.fetched(address.load, FetchedWord::Start)?;
        let byte = self.binary(Op::Add, start, whole)?;
        self.with(Op::ShiftRightLogical, byte, BYTE_TO_DWORD_SHIFT)
    }

    /// `buffer_load_dword*` and `buffer_store_dword*`. Each dword is in range or not on its
    /// own.
    pub(super) fn buffer_dwords(
        &mut self,
        instruction: &Instruction,
        count: u8,
        stores: bool,
    ) -> Result<(), Error> {
        let element = BufferElement::Dwords(count);
        let opened = self.open_buffer(instruction, element, stores)?;
        let zero = self.constant(0)?;
        // The data can overwrite its own address, so everything is worked out first.
        let mut loaded = Vec::new();
        for number in 0..count {
            let address = Address {
                offset: opened.address.offset + u32::from(number) * DWORD_BYTES as u32,
                ..opened.address
            };
            let register = Operand::Vgpr(opened.data.wrapping_add(number));
            let in_range = self.in_range(&address, opened.shape.range())?;
            let dword = self.whole_dword(&address)?;
            if stores {
                let value = self.read(instruction, register)?;
                let mask = self.constant(u32::MAX)?;
                self.store_part(opened.buffer, [dword, value, mask], in_range)?;
            } else {
                let dword = self.select(in_range, dword, zero)?;
                let buffer = opened.buffer;
                let value = self.word(ValueKind::BufferWord { buffer, dword })?;
                loaded.push((register, self.select(in_range, value, zero)?));
            }
        }
        for (register, value) in loaded {
            self.write(instruction, register, value)?;
        }
        Ok(())
    }

    /// Stores the masked bits of one dword when the lane is on and the access is in range.
    fn store_part(
        &mut self,
        resource: ValueId,
        [dword, value, mask]: [ValueId; 3],
        in_range: ValueId,
    ) -> Result<(), Error> {
        let lane = self.lane()?;
        let guard = self.and(lane, in_range)?;
        self.program.block.push(Operation::StoreBits {
            resource,
            dword,
            value,
            mask,
            guard: (self.known(guard) != Some(true)).then_some(guard),
        });
        Ok(())
    }

    /// Dword `number` of some words that start `shift` bits into a dword: the low bits of
    /// word `number`, and the high bits of the one before it.
    fn shifted_word(
        &mut self,
        words: &[ValueId],
        number: usize,
        shift: ValueId,
    ) -> Result<ValueId, Error> {
        let zero = self.constant(0)?;
        let at = |index: Option<usize>| index.and_then(|index| words.get(index).copied());
        let low = match at(Some(number)) {
            Some(word) => self.binary(Op::ShiftLeft, word, shift)?,
            None => zero,
        };
        let Some(before) = at(number.checked_sub(1)) else {
            return Ok(low);
        };
        // `before >> (32 - shift)` in two steps, because a shift by 32 would do nothing.
        let halved = self.with(Op::ShiftRightLogical, before, 1)?;
        let rest = self.with(Op::Xor, shift, SHIFT_MASK)?;
        let high = self.binary(Op::ShiftRightLogical, halved, rest)?;
        self.binary(Op::Or, low, high)
    }

    pub(super) fn formatted_store(
        &mut self,
        instruction: &Instruction,
        channels: u8,
    ) -> Result<(), Error> {
        let opened = self.open_buffer(instruction, BufferElement::Formatted, true)?;
        let Opened {
            address,
            buffer,
            shape,
            data,
        } = opened;
        let format = shape.format()?;
        let in_range = self.in_range(&address, shape.range())?;
        let mut components = Vec::new();
        for channel in (0..channels).take(format.widths.len()) {
            let register = Operand::Vgpr(data.wrapping_add(channel));
            let value = self.read(instruction, register)?;
            components.push(self.encoded(instruction, format, channel.into(), value)?);
        }
        let dword_bytes = DWORD_BYTES as u32;
        let count = address.bytes.div_ceil(dword_bytes);
        let mut words = vec![self.constant(0)?; count as usize];
        for (index, value) in components.into_iter().enumerate() {
            let (first, _) = format
                .component(index)
                .ok_or_else(|| Error::InvalidIr(format!("{format:?} has no component {index}")))?;
            if let Some(word) = words.get_mut((first / u32::BITS) as usize) {
                let placed = self.with(Op::ShiftLeft, value, first % u32::BITS)?;
                *word = self.binary(Op::Or, *word, placed)?;
            }
        }
        let mut masks = Vec::new();
        for number in 0..count {
            let bytes = (address.bytes - number * dword_bytes).min(dword_bytes);
            masks.push(self.constant(u32::MAX >> (u32::BITS - bytes * u8::BITS))?);
        }
        let FirstByte { dword, shift, .. } = self.first_byte(&address)?;
        for number in 0..(address.bytes + LAST_BYTE).div_ceil(dword_bytes) {
            let index = number as usize;
            let at = self.with(Op::Add, dword, number)?;
            let value = self.shifted_word(&words, index, shift)?;
            let mask = self.shifted_word(&masks, index, shift)?;
            self.store_part(buffer, [at, value, mask], in_range)?;
        }
        Ok(())
    }
}
