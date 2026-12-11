//! `buffer_store_format_*` of an element under a dword in a gfx7 dispatch: data formats 1, 2
//! and 3 (8, 16 and 8_8 bits). Its integer channels (UINT, SINT) are each the register's low
//! bits, packed from the element's first bit (reference-matched: shadPS4
//! `ir/passes/lower_buffer_format_to_raw.cpp:128-152`, a bit-field insert of each channel,
//! `backend/spirv/emit_spirv_bitwise_conversion.cpp:111-125`; the wave model's
//! `wave/emit/format_io.rs` `format_store`). Only the element's bytes are written: the other
//! bytes of its dword keep theirs, which an atomic `and` clearing the element's bits and an
//! atomic `or` setting them does, as the wave model writes a part of a dword. A 16-bit element
//! one byte before a dword's end goes on into the next dword. The other number formats are
//! refused by number (docs/waves/S1.md, `5b1e2375`).

use super::Translator;
use crate::constants::{COMPARE_EQUAL, FIELD_FORMAT, NUMBER_FORMAT_SINT, NUMBER_FORMAT_UINT};
use crate::model::{
    BinaryOp, Control, Domain, DwordUpdate, Error, Instruction, Operand, Operation, TexelAtomic,
    UntypedFormat, ValueId,
};

/// The bits of a dword under the byte an element starts at.
const BYTE_IN_DWORD: u32 = 3;
const BITS_PER_BYTE: u32 = 8;

/// A sub-dword store format's channel width in bits and its channels.
pub(super) fn narrow_store_fields(data_format: u8) -> Option<(u32, u8)> {
    match data_format {
        1 => Some((8, 1)),
        2 => Some((16, 1)),
        3 => Some((8, 2)),
        _ => None,
    }
}

impl Translator<'_> {
    /// Stores one element of `format` (a `narrow_store_fields` one) from VGPRs `data` on;
    /// `channels` is how many the instruction stores (0 past them).
    pub(super) fn narrow_store(
        &mut self,
        instruction: &Instruction,
        (data, channels): (u8, u8),
        format: UntypedFormat,
    ) -> Result<(), Error> {
        let Some((bits, count)) = narrow_store_fields(format.data_format()) else {
            return Err(self.untranslated(instruction));
        };
        let number = format.number_format();
        if number != NUMBER_FORMAT_UINT && number != NUMBER_FORMAT_SINT {
            let reason = format!("a sub-dword store in number format {number} has no rule");
            return Err(self.error(instruction, FIELD_FORMAT, reason));
        }
        let Control::Buffer(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let field = self.constant((1u32 << bits) - 1)?;
        let mut packed = self.constant(0)?;
        for channel in 0..count.min(channels) {
            let word = self.read(instruction, Operand::Vgpr(data.wrapping_add(channel)))?;
            let word = self.binary(BinaryOp::And, word, field)?;
            let at = self.constant(u32::from(channel) * bits)?;
            let word = self.binary(BinaryOp::ShiftLeft, word, at)?;
            packed = self.binary(BinaryOp::Or, packed, word)?;
        }
        let element_bits = bits * u32::from(count);
        let ones = self.constant(((1u64 << element_bits) - 1) as u32)?;
        let (buffer, descriptor) = self.any_buffer(instruction, instruction.sources[1])?;
        let bytes = self.address(instruction, control, &descriptor)?;
        let record = self.record(instruction, control)?;
        let record = self.note_record(record, bytes, 0)?;
        self.check_effect(instruction)?;
        // The element's dword, its first bit there, and whether it goes on into the next.
        let inside = self.constant(BYTE_IN_DWORD)?;
        let offset = self.binary(BinaryOp::And, bytes, inside)?;
        let dword = self.binary(BinaryOp::Subtract, bytes, offset)?;
        let (per_byte, byte_bits) = (self.constant(BITS_PER_BYTE)?, self.constant(3)?);
        let shift = self.binary(BinaryOp::ShiftLeft, offset, byte_bits)?;
        let low = [
            self.binary(BinaryOp::ShiftLeft, packed, shift)?,
            self.binary(BinaryOp::ShiftLeft, ones, shift)?,
        ];
        let last = self.constant(BYTE_IN_DWORD)?;
        let crosses = match element_bits > BITS_PER_BYTE {
            true => Some(self.compare_values(Domain::Unsigned, COMPARE_EQUAL, offset, last)?),
            false => None,
        };
        let four = self.constant(BYTE_IN_DWORD + 1)?;
        let next = self.binary(BinaryOp::Add, dword, four)?;
        let high = [
            self.binary(BinaryOp::ShiftRightLogical, packed, per_byte)?,
            self.binary(BinaryOp::ShiftRightLogical, ones, per_byte)?,
        ];
        // Where the update is in its record, as a buffer atomic names it (`buffer_atomic.rs`).
        let place = record.map_or((bytes, false), |(_, inside)| (inside, true));
        // An element past the V#'s range is dropped (`element_range.rs`).
        let element = self.element_inside(&descriptor, bytes)?;
        self.lane_store(|this, lane| {
            let lane = this.and(lane, element)?;
            let lane = this.slot_guard(&descriptor, (record, bytes), lane)?;
            this.masked_dword((buffer, dword, low), lane, place)?;
            if let Some(crosses) = crosses {
                let lane = this.and(lane, crosses)?;
                this.masked_dword((buffer, next, high), lane, place)?;
            }
            Ok(())
        })
    }

    /// Sets the bits `mask` of the dword at byte `dword` to `value`'s there, where `lane`
    /// holds: an atomic `and` with the mask's complement, then an atomic `or` with the value.
    fn masked_dword(
        &mut self,
        (buffer, dword, [value, mask]): (ValueId, ValueId, [ValueId; 2]),
        lane: ValueId,
        (inside, indexed): (ValueId, bool),
    ) -> Result<(), Error> {
        let all = self.constant(u32::MAX)?;
        let kept = self.binary(BinaryOp::Xor, mask, all)?;
        let guard = (self.known(lane) != Some(true)).then_some(lane);
        for (op, word) in [(TexelAtomic::And, kept), (TexelAtomic::Or, value)] {
            let update = DwordUpdate {
                op,
                result: None,
                inside,
                indexed,
                // The module's own range rule (`inside`) bounds it: not a `part` of the check's.
                part: None,
            };
            self.program.block.push(Operation::StoreDword {
                resource: buffer,
                byte_offset: dword,
                value: word,
                guard,
                update: Some(update),
            });
        }
        Ok(())
    }
}
