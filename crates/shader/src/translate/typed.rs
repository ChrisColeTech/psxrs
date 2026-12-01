//! `tbuffer_load_format_*` and `buffer_load_format_*`: one element of a buffer, read in the
//! data and number format the instruction (or, for the untyped class, the V#) names. Real
//! programs index these with computed values (bone indices), so they are buffer reads, not
//! vertex attributes.

use super::Translator;
use crate::constants::{
    BYTE_TO_DWORD_SHIFT, DATA_FORMAT_WORDS, FIELD_FORMAT, NUMBER_FORMAT_FLOAT, NUMBER_FORMAT_SINT,
    NUMBER_FORMAT_SSCALED, NUMBER_FORMAT_UINT, NUMBER_FORMAT_USCALED,
};
use crate::formats::typed_load_components;
use crate::model::{
    BinaryOp, Class, Control, Error, Instruction, Operand, UnaryOp, ValueId, ValueKind,
};

impl Translator<'_> {
    /// A channel the element does not have: 0, or 1 in the fourth place.
    fn missing_channel(&mut self, channel: u8, integer: bool) -> Result<ValueId, Error> {
        let one = if integer { 1 } else { 1.0_f32.to_bits() };
        self.constant(if channel == 3 { one } else { 0 })
    }

    pub(super) fn typed_load(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (Some(count), Control::Buffer(control), Operand::Vgpr(data)) = (
            typed_load_components(instruction.class, instruction.opcode),
            instruction.control,
            instruction.destination,
        ) else {
            return Err(self.untranslated(instruction));
        };
        // The untyped class takes its format from the V#, which only the draw knows.
        if instruction.class != Class::Mtbuf {
            let reason = "a load whose format comes from the V# is not translated";
            return Err(self.error(instruction, FIELD_FORMAT, reason));
        }
        // Elements made of whole dwords are read as they are; the packed formats need
        // unpacking code that is not written yet.
        let Some((_, present)) = DATA_FORMAT_WORDS
            .iter()
            .find(|row| row.0 == control.data_format)
        else {
            let reason = format!("data format {} is not translated", control.data_format);
            return Err(self.error(instruction, FIELD_FORMAT, reason));
        };
        let (convert, integer) = match control.number_format {
            NUMBER_FORMAT_FLOAT => (None, false),
            NUMBER_FORMAT_UINT | NUMBER_FORMAT_SINT => (None, true),
            NUMBER_FORMAT_USCALED => (Some(UnaryOp::UnsignedToFloat), false),
            NUMBER_FORMAT_SSCALED => (Some(UnaryOp::SignedToFloat), false),
            other => {
                let reason = format!("number format {other} on 32-bit components");
                return Err(self.error(instruction, FIELD_FORMAT, reason));
            }
        };
        let (buffer, descriptor) = self.buffer_resource(instruction, instruction.sources[1])?;
        let bytes = self.address(instruction, control, &descriptor)?;
        let shift = self.constant(BYTE_TO_DWORD_SHIFT)?;
        let first = self.binary(BinaryOp::ShiftRightLogical, bytes, shift)?;
        for channel in 0..count {
            let value = if channel < *present {
                let step = self.constant(u32::from(channel))?;
                let dword = self.binary(BinaryOp::Add, first, step)?;
                let word = self.word(ValueKind::BufferWord { buffer, dword })?;
                match convert {
                    Some(op) => self.unary(op, word)?,
                    None => word,
                }
            } else {
                self.missing_channel(channel, integer)?
            };
            let register = Operand::Vgpr(data.wrapping_add(channel));
            self.write(instruction, register, value)?;
        }
        Ok(())
    }
}
