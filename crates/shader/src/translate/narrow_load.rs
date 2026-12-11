//! A typed buffer load of an element whose channels are fields of a dword (8- and 16-bit
//! data formats 1, 2, 3, 5, 10 and 12, and the packed 10_10_10_2 and 2_10_10_10, 8 and 9),
//! in the number format the V# names. An integer channel's
//! bits are sign- or zero-extended to the register's word; a normalized one becomes a float:
//! UNORM `u / (2^n - 1)`, SNORM `max(-1, s / (2^(n-1) - 1))`, SNORM_NZ `(2s + 1) / (2^n - 1)`
//! (the last is reference-matched: shadPS4 `ir/reinterpret.h:81-86` `Sint16ToSnormNz`, and the
//! renderer's fetch path, `renderer/attributes.rs`). A 16-bit FLOAT channel is a half
//! (reference-matched: shadPS4 `ir/passes/lower_buffer_format_to_raw.cpp:72-77`, `Unpack2x16`
//! in the V#'s number format).

#[path = "element_range.rs"]
mod element_range;

use super::Translator;
use crate::constants::{
    BYTE_TO_DWORD_SHIFT, NUMBER_FORMAT_FLOAT, NUMBER_FORMAT_SINT, NUMBER_FORMAT_SNORM,
    NUMBER_FORMAT_SNORM_NZ, NUMBER_FORMAT_UINT, NUMBER_FORMAT_UNORM,
};
use crate::model::{
    BinaryOp, ChannelSelect, Error, Instruction, Operand, UnaryOp, UntypedFormat, ValueId,
    ValueKind,
};
use crate::translate::built::Descriptor;

/// A sub-dword or packed data format's channels: each one's first bit and width in bits.
fn fields(data_format: u8) -> Option<&'static [(u32, u32)]> {
    Some(match data_format {
        1 => &[(0, 8)],
        2 => &[(0, 16)],
        3 => &[(0, 8), (8, 8)],
        5 => &[(0, 16), (16, 16)],
        // 10_10_10_2 and 2_10_10_10, read as one layout: x, y and z ten bits each from bit 0,
        // w in bits 30-31 (the wave model's `wave/emit/packed.rs`, reference-matched there).
        8 | 9 => &[(0, 10), (10, 10), (20, 10), (30, 2)],
        10 => &[(0, 8), (8, 8), (16, 8), (24, 8)],
        // 16_16_16_16: four 16-bit channels in two dwords (shadPS4 `Format16_16_16_16` = 12).
        12 => &[(0, 16), (16, 16), (32, 16), (48, 16)],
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
        (buffer, descriptor): (ValueId, &Descriptor),
        bytes: ValueId,
    ) -> Result<(), Error> {
        let Some(fields) = fields(data_format) else {
            return Err(self.untranslated(instruction));
        };
        let channels = fields.len();
        let known = [
            NUMBER_FORMAT_UNORM,
            NUMBER_FORMAT_SNORM,
            NUMBER_FORMAT_SNORM_NZ,
            NUMBER_FORMAT_UINT,
            NUMBER_FORMAT_SINT,
        ];
        let half = number_format == NUMBER_FORMAT_FLOAT && fields.iter().all(|it| it.1 == 16);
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
        let inside = self.element_inside(descriptor, bytes)?;
        for channel in 0..count {
            let select = match untyped {
                Some(format) => format.channel(channel),
                None => ChannelSelect::Component(usize::from(channel)),
            };
            let value = match select {
                ChannelSelect::Component(component) if component < channels => {
                    let (bit, width) = fields[component];
                    let field = self.narrow_channel((buffer, bytes), (bit, width, signed))?;
                    let value = self.narrow_number(instruction, (width, number_format), field)?;
                    self.select(inside, value, zero)?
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

    /// The field of `width` bits from bit `bit` of the element at byte `bytes`, sign-extended
    /// when `signed`.
    fn narrow_channel(
        &mut self,
        (buffer, bytes): (ValueId, ValueId),
        (bit, width, signed): (u32, u32, bool),
    ) -> Result<ValueId, Error> {
        let step = self.constant(bit / u8::BITS)?;
        let byte = self.binary(BinaryOp::Add, bytes, step)?;
        let shift = self.constant(BYTE_TO_DWORD_SHIFT)?;
        let dword = self.binary(BinaryOp::ShiftRightLogical, byte, shift)?;
        let within = self.constant(3)?;
        let within = self.binary(BinaryOp::And, byte, within)?;
        let three = self.constant(3)?;
        let bits = self.binary(BinaryOp::ShiftLeft, within, three)?;
        let extra = self.constant(bit % u8::BITS)?;
        let bits = self.binary(BinaryOp::Add, bits, extra)?;
        let word = self.guarded_word(ValueKind::BufferWord { buffer, dword })?;
        let shifted = self.binary(BinaryOp::ShiftRightLogical, word, bits)?;
        let mask = self.constant(((1u64 << width) - 1) as u32)?;
        let field = self.binary(BinaryOp::And, shifted, mask)?;
        if !signed {
            return Ok(field);
        }
        let bits = self.constant(u32::BITS - width)?;
        let high = self.binary(BinaryOp::ShiftLeft, field, bits)?;
        self.binary(BinaryOp::ShiftRightArithmetic, high, bits)
    }

    /// A channel's field of `bits` bits as its number format reads it.
    fn narrow_number(
        &mut self,
        instruction: &Instruction,
        (bits, number_format): (u32, u8),
        field: ValueId,
    ) -> Result<ValueId, Error> {
        let (dividend, divisor, op) = match number_format {
            NUMBER_FORMAT_UINT | NUMBER_FORMAT_SINT => return Ok(field),
            NUMBER_FORMAT_FLOAT if bits == 16 => return self.unary(UnaryOp::HalfToFloat, field),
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
