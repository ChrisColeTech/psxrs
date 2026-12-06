//! `tbuffer_load_format_*` (MTBUF): one element of a buffer, in the format the instruction
//! names, through any V# a MUBUF dword access takes, at the same byte address (`address`).
//!
//! Each part of the element (four bytes, or what is left) is read from the dword holding its
//! first byte and the dword holding its last, the same one when it doesn't cross, and joined
//! at the byte: any alignment reads the bytes the console does. A dispatch's check bounds those
//! bytes (`ByteRead`), so an access at any byte is checked by its own place.
//!
//! **The V#'s selects are not used:** channel `c` is component `c`, and a channel past the
//! format's last is 0 (rps5e `interp/buffer.rs` `format_source`; AnyPS5
//! `SpirvRuntimeBuffer.cpp:465`). The V#'s format isn't either.

use crate::constants::gfx10::FIELD_BUFFER;
use crate::constants::{BYTE_TO_DWORD_SHIFT, DWORD_BYTES};
use crate::model::gfx10::BufferFormat;
use crate::model::{
    BinaryOp as Op, ByteRead, Control, Error, Instruction, Operand, ValueId, ValueKind,
};
use crate::translate::Translator;

/// The bits of a byte address inside its dword, and how far left they are as bits.
const BYTE_MASK: u32 = 3;
const BYTE_TO_BIT_SHIFT: u32 = 3;
const DWORD: u32 = DWORD_BYTES as u32;

impl Translator<'_> {
    /// The dword numbered `dword`, read for `count` bytes from `byte` on.
    fn read_bytes(
        &mut self,
        buffer: ValueId,
        dword: ValueId,
        byte: ValueId,
        count: u32,
    ) -> Result<ValueId, Error> {
        let count = u8::try_from(count).map_err(|_| Error::InvalidIr("a part's bytes".into()))?;
        self.program
            .byte_reads
            .push(ByteRead { dword, byte, count });
        self.word(ValueKind::BufferWord { buffer, dword })
    }

    pub(super) fn typed_buffer_load(
        &mut self,
        instruction: &Instruction,
        channels: u8,
    ) -> Result<(), Error> {
        let (Control::Buffer(control), Operand::Vgpr(data)) =
            (instruction.control, instruction.destination)
        else {
            return Err(self.untranslated(instruction));
        };
        let number = u32::from(control.data_format);
        let Some(format) = BufferFormat::of(number) else {
            let reason = format!("format {number} has no buffer layout");
            return Err(self.error(instruction, FIELD_BUFFER, reason));
        };
        let (buffer, descriptor) = match self.any_buffer(instruction, instruction.sources[1]) {
            Ok(found) => found,
            // A V# loaded at run time (`guest/buffer_typed.rs`).
            Err(refused) => {
                let shape = (control, data, channels);
                return self.loaded_typed(instruction, shape, format, refused);
            }
        };
        let first = self.address(instruction, control, &descriptor)?;
        let record = self.record(instruction, control)?;
        let mut words = Vec::new();
        for part in 0..format.bytes().div_ceil(DWORD) {
            let count = (format.bytes() - part * DWORD).min(DWORD);
            let byte = match part {
                0 => first,
                _ => self.with(Op::Add, first, part * DWORD)?,
            };
            self.note_record(record, byte, part as u8)?;
            let low = self.with(Op::ShiftRightLogical, byte, BYTE_TO_DWORD_SHIFT)?;
            let low = self.read_bytes(buffer, low, byte, count)?;
            let inside = self.with(Op::And, byte, BYTE_MASK)?;
            let shift = self.with(Op::ShiftLeft, inside, BYTE_TO_BIT_SHIFT)?;
            let word = match count {
                1 => self.binary(Op::ShiftRightLogical, low, shift)?,
                _ => {
                    let last = self.with(Op::Add, byte, count - 1)?;
                    let high = self.with(Op::ShiftRightLogical, last, BYTE_TO_DWORD_SHIFT)?;
                    let high = self.read_bytes(buffer, high, byte, count)?;
                    self.joined(low, high, shift)?
                }
            };
            words.push(word);
        }
        for channel in 0..channels {
            let component = usize::from(channel);
            let value = match component < format.widths.len() {
                true => self.component(&words, format, component)?,
                false => self.constant(0)?,
            };
            let register = Operand::Vgpr(data.wrapping_add(channel));
            self.write(instruction, register, value)?;
        }
        Ok(())
    }
}
