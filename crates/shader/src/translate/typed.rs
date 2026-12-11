//! `tbuffer_load_format_*` and `buffer_load_format_*`: one element of a buffer, read in the
//! data and number format the instruction (or, for the untyped class, the V#) names. Real
//! programs index these with computed values (bone indices), so they are buffer reads, not
//! vertex attributes.
//!
//! The untyped class takes its format from `ShaderRegisters::untyped_formats`, which the draw
//! reads from each load's V# (`UntypedFormat`); the load's V# location is kept, in program
//! order, so the draw knows where to look. A V# whose data format is 0 (invalid) reads raw
//! dwords (rps5e behaviour, docs/12 F8).

use super::Translator;
use super::built::Descriptor;

#[path = "narrow_load.rs"]
mod narrow_load;
#[path = "narrow_store.rs"]
mod narrow_store;
use crate::constants::{
    BYTE_TO_DWORD_SHIFT, DATA_FORMAT_WORDS, FIELD_FORMAT, NUMBER_FORMAT_FLOAT, NUMBER_FORMAT_SINT,
    NUMBER_FORMAT_SSCALED, NUMBER_FORMAT_UINT, NUMBER_FORMAT_USCALED,
};
use crate::formats::typed_load_components;
use crate::model::{
    BinaryOp, ChannelSelect, Class, Control, Error, Instruction, Operand, ShaderStage, UnaryOp,
    UntypedFormat, ValueId, ValueKind,
};

impl Translator<'_> {
    /// A channel the element does not have: 0, or 1 in the fourth place.
    fn missing_channel(&mut self, channel: u8, integer: bool) -> Result<ValueId, Error> {
        let one = if integer { 1 } else { 1.0_f32.to_bits() };
        self.constant(if channel == 3 { one } else { 0 })
    }

    /// The untyped load's format: the draw's, or the planning one, or a refusal by name.
    fn untyped_format(&self, instruction: &Instruction) -> Result<UntypedFormat, Error> {
        let registers = &self.binary.registers;
        let found = registers.untyped_formats.get(self.program.untyped.len());
        let planned = registers
            .untyped_planning
            .then_some(UntypedFormat::PLANNING);
        found.copied().or(planned).ok_or_else(|| {
            let reason = "a load whose format comes from the V# is not translated";
            self.error(instruction, FIELD_FORMAT, reason)
        })
    }

    pub(super) fn typed_load(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (Some(count), Control::Buffer(control), Operand::Vgpr(data)) = (
            typed_load_components(instruction.class, instruction.opcode),
            instruction.control,
            instruction.destination,
        ) else {
            return Err(self.untranslated(instruction));
        };
        let untyped = match instruction.class {
            Class::Mtbuf => None,
            _ => Some(self.untyped_format(instruction)?),
        };
        let (data_format, number_format) = match untyped {
            Some(format) => (format.data_format(), format.number_format()),
            None => (control.data_format, control.number_format),
        };
        let (buffer, descriptor) = self.buffer_resource(instruction, instruction.sources[1])?;
        if untyped.is_some() {
            self.program.untyped.push(descriptor.clone());
        }
        let descriptor = Descriptor::Words(descriptor);
        let bytes = self.address(instruction, control, &descriptor)?;
        // A sub-dword element's channels are fields of a dword: read as integers, in a draw
        // or a gfx7 dispatch (docs/waves/W2c.md §2).
        let fields = self.binary.stage != ShaderStage::Compute
            || self.binary.generation == crate::model::Generation::Gfx7;
        if fields && Self::narrow(data_format) {
            return self.narrow_load(
                instruction,
                (data_format, number_format),
                untyped,
                count,
                (buffer, &descriptor),
                bytes,
            );
        }
        // Elements made of whole dwords are read as they are; the packed formats need
        // unpacking code that is not written yet. An untyped V# with no data format reads raw
        // dwords.
        let raw = untyped.is_some() && data_format == 0;
        let present = match DATA_FORMAT_WORDS.iter().find(|row| row.0 == data_format) {
            Some((_, present)) => *present,
            None if raw => count,
            None => {
                let reason = format!(
                    "data format {data_format} (number format {number_format}) is not translated"
                );
                return Err(self.error(instruction, FIELD_FORMAT, reason));
            }
        };
        let (convert, integer) = match number_format {
            _ if raw => (None, false),
            NUMBER_FORMAT_FLOAT => (None, false),
            NUMBER_FORMAT_UINT | NUMBER_FORMAT_SINT => (None, true),
            NUMBER_FORMAT_USCALED => (Some(UnaryOp::UnsignedToFloat), false),
            NUMBER_FORMAT_SSCALED => (Some(UnaryOp::SignedToFloat), false),
            other => {
                let reason = format!("number format {other} on 32-bit components");
                return Err(self.error(instruction, FIELD_FORMAT, reason));
            }
        };
        // In a dispatch, a formatted element's reads are placed at its dwords so the check
        // bounds each by the V#'s record (or its bytes) as a dword access is.
        let record = match self.binary.stage {
            ShaderStage::Compute => self.record(instruction, control)?,
            _ => None,
        };
        let shift = self.constant(BYTE_TO_DWORD_SHIFT)?;
        let first = self.binary(BinaryOp::ShiftRightLogical, bytes, shift)?;
        for channel in 0..count {
            let select = match untyped {
                Some(format) if !raw => format.channel(channel),
                _ => ChannelSelect::Component(usize::from(channel)),
            };
            let value = match select {
                ChannelSelect::Component(component) if component < usize::from(present) => {
                    let step = self.constant(component as u32)?;
                    let dword = self.binary(BinaryOp::Add, first, step)?;
                    self.note_record(record, dword, component as u8)?;
                    let word = self.guarded_word(ValueKind::BufferWord { buffer, dword })?;
                    match convert {
                        Some(op) => self.unary(op, word)?,
                        None => word,
                    }
                }
                ChannelSelect::Component(component) => {
                    self.missing_channel(component as u8, integer)?
                }
                ChannelSelect::Zero => self.constant(0)?,
                ChannelSelect::One => self.missing_channel(3, integer)?,
            };
            let register = Operand::Vgpr(data.wrapping_add(channel));
            self.write(instruction, register, value)?;
        }
        Ok(())
    }

    /// `buffer_store_format_*` in a gfx7 dispatch: one element in the data format its V# names,
    /// whole dwords, or an element under a dword (`narrow_store.rs`). The element
    /// has the V#'s components (`DATA_FORMAT_WORDS`), each from its channel's register or 0 past
    /// the store's channels, stored as dwords (`translate/buffer_stores.rs`). A data format of 0
    /// stores the raw dwords.
    pub(super) fn gfx7_formatted_store(
        &mut self,
        instruction: &Instruction,
        channels: u8,
    ) -> Result<(), Error> {
        let Operand::Vgpr(data) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        if self.binary.stage != ShaderStage::Compute {
            let reason = "a formatted store outside a dispatch has no rule";
            return Err(self.error(instruction, FIELD_FORMAT, reason));
        }
        let Operand::Sgpr(resource) = instruction.sources[1] else {
            return Err(self.untranslated(instruction));
        };
        let (_, control) = self.store_words(instruction, resource)?;
        let format = UntypedFormat::of_gfx7(control)?;
        let data_format = format.data_format();
        if narrow_store::narrow_store_fields(data_format).is_some() {
            return self.narrow_store(instruction, (data, channels), format);
        }
        let present = match DATA_FORMAT_WORDS.iter().find(|row| row.0 == data_format) {
            Some((_, present)) => *present,
            None if data_format == 0 => channels,
            None => {
                let reason = format!("data format {data_format} is not translated");
                return Err(self.error(instruction, FIELD_FORMAT, reason));
            }
        };
        let mut dwords = Vec::with_capacity(usize::from(present));
        for channel in 0..present {
            let dword = match channel < channels {
                true => self.read(instruction, Operand::Vgpr(data.wrapping_add(channel)))?,
                false => self.constant(0)?,
            };
            dwords.push(dword);
        }
        self.store_dwords(instruction, &dwords)
    }
}
