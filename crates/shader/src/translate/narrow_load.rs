//! A typed buffer load of an element whose channels are fields of a dword (8- and 16-bit
//! data formats 1, 2, 3, 5 and 12), in the number format the V# names. An integer channel's
//! bits are sign- or zero-extended to the register's word; a normalized one becomes a float:
//! UNORM `u / (2^n - 1)`, SNORM `max(-1, s / (2^(n-1) - 1))`, SNORM_NZ `(2s + 1) / (2^n - 1)`
//! (the last is reference-matched: shadPS4 `ir/reinterpret.h:81-86` `Sint16ToSnormNz`, and the
//! renderer's fetch path, `renderer/attributes.rs`). A 16-bit FLOAT channel is a half
//! (reference-matched: shadPS4 `ir/passes/lower_buffer_format_to_raw.cpp:72-77`, `Unpack2x16`
//! in the V#'s number format).

use super::Translator;
use crate::constants::{
    BYTE_TO_DWORD_SHIFT, NUMBER_FORMAT_FLOAT, NUMBER_FORMAT_SINT, NUMBER_FORMAT_SNORM,
    NUMBER_FORMAT_SNORM_NZ, NUMBER_FORMAT_UINT, NUMBER_FORMAT_UNORM,
};
use crate::model::{
    BinaryOp, ChannelSelect, Error, Instruction, Operand, UnaryOp, UntypedFormat, ValueId,
    ValueKind,
};

/// A sub-dword data format's channel width in bytes, its channels, and its channel mask.
fn fields(data_format: u8) -> Option<(u32, u8, u32)> {
    Some(match data_format {
        1 => (1, 1, 0xff),
        2 => (2, 1, 0xffff),
        3 => (1, 2, 0xff),
        5 => (2, 2, 0xffff),
        // 8_8 and 8_8_8_8: 8-bit channels of one dword.
        8 => (1, 2, 0xff),
        10 => (1, 4, 0xff),
        // 16_16_16_16: four 16-bit channels in two dwords (shadPS4 `Format16_16_16_16` = 12).
        12 => (2, 4, 0xffff),
        _ => return None,
    })
}

/// Whether a number format reads its fields as floats.
fn floating(number: u8) -> bool {
    matches!(
        number,
        NUMBER_FORMAT_UNORM | NUMBER_FORMAT_SNORM | NUMBER_FORMAT_SNORM_NZ | NUMBER_FORMAT_FLOAT
    )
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
        let known = [
            NUMBER_FORMAT_UNORM,
            NUMBER_FORMAT_SNORM,
            NUMBER_FORMAT_SNORM_NZ,
            NUMBER_FORMAT_UINT,
            NUMBER_FORMAT_SINT,
        ];
        let half = number_format == NUMBER_FORMAT_FLOAT && width == 2;
        if !known.contains(&number_format) && !half {
            let reason = format!(
                "data format {data_format}, number format {number_format} on a narrow element"
            );
            return Err(self.error(instruction, crate::constants::FIELD_FORMAT, reason));
        }
        let signed = matches!(
            number_format,
            NUMBER_FORMAT_SINT | NUMBER_FORMAT_SNORM | NUMBER_FORMAT_SNORM_NZ
        );
        let Operand::Vgpr(data) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        let one = match floating(number_format) {
            true => 1.0_f32.to_bits(),
            false => 1,
        };
        let (one, zero) = (self.constant(one)?, self.constant(0)?);
        for channel in 0..count {
            let select = match untyped {
                Some(format) => format.channel(channel),
                None => ChannelSelect::Component(usize::from(channel)),
            };
            let value = match select {
                ChannelSelect::Component(component) if component < usize::from(channels) => {
                    let field = self
                        .narrow_channel((buffer, bytes, (width, mask, signed)), component as u8)?;
                    self.narrow_number(instruction, (width, number_format), field)?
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
        let word = self.guarded_word(ValueKind::BufferWord { buffer, dword })?;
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

    /// A channel's field as its number format reads it.
    fn narrow_number(
        &mut self,
        instruction: &Instruction,
        (width, number_format): (u32, u8),
        field: ValueId,
    ) -> Result<ValueId, Error> {
        let bits = width * u8::BITS;
        let (dividend, divisor, op) = match number_format {
            NUMBER_FORMAT_UINT | NUMBER_FORMAT_SINT => return Ok(field),
            NUMBER_FORMAT_FLOAT if width == 2 => return self.unary(UnaryOp::HalfToFloat, field),
            NUMBER_FORMAT_UNORM => (field, ((1u64 << bits) - 1) as f32, UnaryOp::UnsignedToFloat),
            NUMBER_FORMAT_SNORM => {
                let most = ((1u64 << (bits - 1)) - 1) as f32;
                (field, most, UnaryOp::SignedToFloat)
            }
            NUMBER_FORMAT_SNORM_NZ => {
                let two = self.constant(2)?;
                let doubled = self.binary(BinaryOp::Multiply, field, two)?;
                let one = self.constant(1)?;
                let biased = self.binary(BinaryOp::Add, doubled, one)?;
                (biased, ((1u64 << bits) - 1) as f32, UnaryOp::SignedToFloat)
            }
            other => {
                let reason = format!("number format {other} on a narrow element");
                return Err(self.error(instruction, crate::constants::FIELD_FORMAT, reason));
            }
        };
        let float = self.unary(op, dividend)?;
        let divisor = self.constant(divisor.to_bits())?;
        let value = self.binary(BinaryOp::FloatDivide, float, divisor)?;
        match number_format {
            // SNORM's -2^(n-1) sits below -1: the console and the device clamp it.
            NUMBER_FORMAT_SNORM => {
                let minus_one = self.constant((-1.0_f32).to_bits())?;
                self.binary(BinaryOp::FloatMaximum, value, minus_one)
            }
            _ => Ok(value),
        }
    }
}
