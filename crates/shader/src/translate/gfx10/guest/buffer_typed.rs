//! `tbuffer_load_format_*` through a V# loaded at run time: the element in the instruction's
//! format, channel `c` component `c` (as `typed_buffer.rs`), its bytes read through the guest
//! map (`buffer.rs`). Reference-matched (rps5e `interp/buffer.rs` `buffer_format`): the range
//! check is all or nothing over the element, each component's bytes by `buffer_in_bounds`,
//! which for a format's components, one after another, is the whole element's bytes at the
//! access's offset. Any alignment of the base or the offsets: each part of the element (four
//! bytes, or what is left) is joined from the dwords holding its first and its last byte, as
//! `typed_buffer.rs` does, so only the swizzled, lane-added and other-typed shapes stop the
//! run, and an element in range whose 32-bit offset wraps inside it (rps5e wraps each
//! component's offset apart; nothing here does that). Out of range every dword reads 0, and so
//! does every component.

use super::buffer::DWORD;
use crate::constants::COMPARE_LESS as LESS;
use crate::model::gfx10::BufferFormat;
use crate::model::{BinaryOp as Op, BufferControl, Domain, Error, Instruction, Operand, ValueId};
use crate::translate::Translator;

/// The bits of a byte address inside its dword, and how far left they are as bits.
const BYTE_MASK: u32 = 3;
const BYTE_TO_BIT_SHIFT: u32 = 3;

impl Translator<'_> {
    /// The dword holding byte `byte` past the base.
    pub(super) fn dword_of(
        &mut self,
        base: (ValueId, ValueId),
        byte: ValueId,
    ) -> Result<[ValueId; 2], Error> {
        let [low, high] = self.plus(base, byte)?;
        Ok([self.with(Op::And, low, !BYTE_MASK)?, high])
    }

    /// `tbuffer_load_format_*` of `channels` channels into `data` on, in `format`.
    pub(in crate::translate) fn loaded_typed(
        &mut self,
        instruction: &Instruction,
        (control, data, channels): (BufferControl, u8, u8),
        format: BufferFormat,
        refused: Error,
    ) -> Result<(), Error> {
        let access = self.loaded_access(instruction, control, refused)?;
        let bytes = format.bytes();
        let inside = self.in_range_at(&access, access.offset, bytes)?;
        let unruled = self.unruled(&access, false)?;
        // An element whose 32-bit offset wraps inside it has no rule either.
        let last = self.with(Op::Add, access.relative, bytes - 1)?;
        let wraps = self.compare_values(Domain::Unsigned, LESS, last, access.relative)?;
        let wraps = self.and(wraps, inside)?;
        let unruled = self.or(unruled, wraps)?;
        let mut reads = Vec::new();
        let mut shifts = Vec::new();
        for part in 0..bytes.div_ceil(DWORD) {
            let count = (bytes - part * DWORD).min(DWORD);
            let byte = self.with(Op::Add, access.relative, part * DWORD)?;
            let [low, _] = self.plus(access.base, byte)?;
            let inside_dword = self.with(Op::And, low, BYTE_MASK)?;
            shifts.push(self.with(Op::ShiftLeft, inside_dword, BYTE_TO_BIT_SHIFT)?);
            reads.push((self.dword_of(access.base, byte)?, inside));
            let last = self.with(Op::Add, byte, count - 1)?;
            reads.push((self.dword_of(access.base, last)?, inside));
        }
        let loaded = self.guest_reads(reads, unruled)?;
        let mut words = Vec::new();
        for (pair, shift) in loaded.chunks(2).zip(shifts) {
            words.push(self.joined(pair[0], pair[1], shift)?);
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
