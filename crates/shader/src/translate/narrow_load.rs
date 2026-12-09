//! A typed buffer load of an element whose channels are fields of a dword (8- and 16-bit
//! data formats 1, 2, 3 and 5). Only integer number formats are translated: a channel's bits
//! are sign- or zero-extended to the register's word. reference-matched: shadPS4
//! `frontend/translate/vector_memory.cpp` reads a formatted element's data format, and
//! `ir/reinterpret.h` maps Uint/Sint to the word as it is.

use super::Translator;
use crate::constants::{BYTE_TO_DWORD_SHIFT, NUMBER_FORMAT_SINT, NUMBER_FORMAT_UINT};
use crate::model::{
    BinaryOp, ChannelSelect, Error, Instruction, Operand, UntypedFormat, ValueId, ValueKind,
};

/// A sub-dword data format's channel width in bytes, its channels, and its channel mask.
fn fields(data_format: u8) -> Option<(u32, u8, u32)> {
    Some(match data_format {
        1 => (1, 1, 0xff),
        2 => (2, 1, 0xffff),
        3 => (1, 2, 0xff),
        5 => (2, 2, 0xffff),
        _ => return None,
    })
}

impl Translator<'_> {
    /// Whether `data_format` is a sub-dword element.
    pub(super) fn narrow(data_format: u8) -> bool {
        fields(data_format).is_some()
    }

    /// Reads `count` channels of one element at byte `bytes`, each field of its dword.
    pub(super) fn narrow_load(
        &mut self,
        instruction: &Instruction,
        (data_format, number_format): (u8, u8),
        untyped: Option<UntypedFormat>,
        count: u8,
        buffer: ValueId,
        bytes: ValueId,
    ) -> Result<(), Error> {
        let Some((width, channels, mask)) = fields(data_format) else {
            return Err(self.untranslated(instruction));
        };
        if !matches!(number_format, NUMBER_FORMAT_UINT | NUMBER_FORMAT_SINT) {
            let reason = format!(
                "data format {data_format}, number format {number_format} on a narrow element"
            );
            return Err(self.error(instruction, crate::constants::FIELD_FORMAT, reason));
        }
        let signed = number_format == NUMBER_FORMAT_SINT;
        let Operand::Vgpr(data) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        for channel in 0..count {
            let select = match untyped {
                Some(format) => format.channel(channel),
                None => ChannelSelect::Component(usize::from(channel)),
            };
            let value = match select {
                ChannelSelect::Component(component) if component < usize::from(channels) => {
                    self.narrow_channel((buffer, bytes, (width, mask, signed)), component as u8)?
                }
                // A channel the element does not have: 0, or 1 in the fourth place.
                ChannelSelect::Component(_) => one,
                ChannelSelect::Zero => zero,
                ChannelSelect::One => one,
            };
            self.write(
                instruction,
                Operand::Vgpr(data.wrapping_add(channel)),
                value,
            )?;
        }
        Ok(())
    }

    fn narrow_channel(
        &mut self,
        (buffer, bytes, (width, mask, signed)): (ValueId, ValueId, (u32, u32, bool)),
        channel: u8,
    ) -> Result<ValueId, Error> {
        let step = self.constant(u32::from(channel) * width)?;
        let byte = self.binary(BinaryOp::Add, bytes, step)?;
        let shift = self.constant(BYTE_TO_DWORD_SHIFT)?;
        let dword = self.binary(BinaryOp::ShiftRightLogical, byte, shift)?;
        let within = self.constant(3)?;
        let within = self.binary(BinaryOp::And, byte, within)?;
        let three = self.constant(3)?;
        let bits = self.binary(BinaryOp::ShiftLeft, within, three)?;
        let word = self.word(ValueKind::BufferWord { buffer, dword })?;
        let shifted = self.binary(BinaryOp::ShiftRightLogical, word, bits)?;
        let mask = self.constant(mask)?;
        let field = self.binary(BinaryOp::And, shifted, mask)?;
        if !signed {
            return Ok(field);
        }
        let bits = self.constant(u32::BITS - width * u8::BITS)?;
        let high = self.binary(BinaryOp::ShiftLeft, field, bits)?;
        self.binary(BinaryOp::ShiftRightArithmetic, high, bits)
    }
}
