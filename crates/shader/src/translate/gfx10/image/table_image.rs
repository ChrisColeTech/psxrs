//! A T# each lane picks from a bindless table. GTA VI's pixel programs pick it in a waterfall
//! loop: `v_readfirstlane_b32 s, v` (the lane's own `v` there), `s_lshl_b32 s, s, 5`,
//! `s_buffer_load_dwordx8 t, table, s`, then an image instruction through `t`. The eight words
//! are then `BufferWord`s of one V# at dwords `first + i`, with `first` the lane's byte offset
//! `e << 5` (plus whole T#s) over four: entry `e` of the T#s, 32 bytes each, in the table.
//!
//! The console reads the T# at that place in each lane; a scalar load past the V#'s range
//! reads 0, and a T# of zeros reads as 0. The module indexes an array of every whole T# of the
//! table, then the null image, by the entry or, past them, the null image's place
//! (`ValueKind::TableImage`). The renderer binds that array (`TableImageResource`).

use crate::constants::{COMPARE_LESS as LESS, IMAGE_DESCRIPTOR_DWORDS};
use crate::model::{
    BinaryOp, Domain, Error, ImageShape, Instruction, Operand, ValueId, ValueKind, WordPath,
};
use crate::translate::Translator;
use crate::translate::built::Descriptor;
use crate::translate::gfx10::COMPARE_EQUAL as EQUAL;

/// The bytes of one T#, as a shift.
const ENTRY_SHIFT: u32 = 5;
/// A byte offset to a dword number.
const DWORD_SHIFT: u32 = 2;

impl Translator<'_> {
    fn constant_of(&self, id: ValueId) -> Option<u32> {
        match self.kind_of(id)? {
            ValueKind::Constant(value) => Some(*value),
            _ => None,
        }
    }

    /// `(left, constant)` when `id` is `op` of a value and a constant.
    fn with_constant(&self, id: ValueId, op: BinaryOp) -> Option<(ValueId, u32)> {
        match self.kind_of(id)? {
            ValueKind::Binary {
                op: found,
                left,
                right,
            } if *found == op => Some((*left, self.constant_of(*right)?)),
            _ => None,
        }
    }

    /// The buffer and the dword number of a loaded word: a `BufferWord`, or in a dispatch the
    /// range-checked one (`gfx10/guest/bounded.rs`: 0 out of range, which a table's entry past
    /// its whole ones gives too, as the null image).
    fn loaded_word(&self, word: ValueId) -> Option<(ValueId, ValueId)> {
        match self.kind_of(word)? {
            ValueKind::BufferWord { buffer, dword } => Some((*buffer, *dword)),
            // `inside ? BufferWord(t, inside ? d : 0) : 0`, as `scalar_word` makes it.
            ValueKind::Select {
                condition,
                if_true,
                if_false,
            } if self.constant_of(*if_false) == Some(0) => {
                let ValueKind::BufferWord { buffer, dword } = self.kind_of(*if_true)? else {
                    return None;
                };
                let (_, placed) = self
                    .program
                    .bounded
                    .iter()
                    .find(|(read, _)| read == dword)?;
                let same = matches!(
                    self.kind_of(*dword)?,
                    ValueKind::Select { condition: read, .. } if read == condition
                );
                same.then_some((*buffer, *placed))
            }
            _ => None,
        }
    }

    /// The table and the first dword of `BufferWord`s at consecutive dwords.
    pub(super) fn table_words(&self, words: &[ValueId]) -> Option<(ValueId, ValueId)> {
        let mut found = None;
        for (index, word) in (0..).zip(words) {
            let (buffer, dword) = self.loaded_word(*word)?;
            let (first, step) = self.with_constant(dword, BinaryOp::Add)?;
            if step != index || found.is_some_and(|it| it != (buffer, first)) {
                return None;
            }
            found = Some((buffer, first));
        }
        found
    }

    /// The entry a first dword of `(e << s) >> 2`, or of `((e << s) + k << s) >> 2`, names,
    /// for entries of `1 << s` bytes (`shift`).
    pub(super) fn table_entry(
        &mut self,
        first: ValueId,
        shift: u32,
    ) -> Result<Option<ValueId>, Error> {
        let Some((bytes, DWORD_SHIFT)) = self.with_constant(first, BinaryOp::ShiftRightLogical)
        else {
            return Ok(None);
        };
        // Scalar writes in this block show as written (`scalar_seen`).
        let bytes = self.scalar_seen(bytes);
        let entry_bytes = 1 << shift;
        let (shifted, more) = match self.with_constant(bytes, BinaryOp::Add) {
            Some((shifted, more)) if more.is_multiple_of(entry_bytes) => (shifted, more),
            Some(_) => return Ok(None),
            None => (bytes, 0),
        };
        let shifted = self.scalar_seen(shifted);
        match self.with_constant(shifted, BinaryOp::ShiftLeft) {
            Some((entry, found)) if found == shift => {
                let entry = self.scalar_seen(entry);
                match more {
                    0 => Ok(Some(entry)),
                    _ => self
                        .with(BinaryOp::Add, entry, more / entry_bytes)
                        .map(Some),
                }
            }
            _ => Ok(None),
        }
    }

    /// The table's V# words, as values the draw works out.
    fn table_descriptor(&mut self, buffer: ValueId) -> Result<Option<[ValueId; 4]>, Error> {
        let path: WordPath = match self.kind_of(buffer) {
            Some(ValueKind::BuiltBuffer { descriptor }) => return Ok(Some(*descriptor)),
            Some(ValueKind::Buffer { descriptor }) => descriptor.clone(),
            _ => return Ok(None),
        };
        let mut words = [ValueId(0); 4];
        for (index, word) in (0..).zip(&mut words) {
            let Some(location) = path.offset(index) else {
                return Ok(None);
            };
            *word = self.draw_value(location)?;
        }
        Ok(Some(words))
    }

    /// The T# in the eight SGPRs from `operand` as an entry of a bindless table, when it is
    /// one (the module's doc).
    pub(super) fn table_image(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        shape: ImageShape,
    ) -> Result<Option<ValueKind>, Error> {
        let Operand::Sgpr(base) = operand else {
            return Ok(None);
        };
        let mut words = Vec::new();
        for index in 0..IMAGE_DESCRIPTOR_DWORDS as u8 {
            let register = Operand::Sgpr(base.saturating_add(index));
            match self.read(instruction, register) {
                Ok(value) => words.push(self.scalar_seen(value)),
                Err(_) => return Ok(None),
            }
        }
        let Some((table, index)) = self.table_index(&words, ENTRY_SHIFT)? else {
            return Ok(None);
        };
        Ok(Some(ValueKind::TableImage {
            table,
            index,
            shape,
        }))
    }

    /// The table's V# and the entry `words` (`BufferWord`s at consecutive dwords) are, of
    /// `1 << shift` bytes each: past the table's whole entries, their count, which names what
    /// the renderer binds after them.
    pub(super) fn table_index(
        &mut self,
        words: &[ValueId],
        shift: u32,
    ) -> Result<Option<([ValueId; 4], ValueId)>, Error> {
        let Some((buffer, first)) = self.table_words(words) else {
            return Ok(None);
        };
        let found = (
            self.table_entry(first, shift)?,
            self.table_descriptor(buffer)?,
        );
        let (Some(entry), Some(table)) = found else {
            return Ok(None);
        };
        let descriptor = Descriptor::Built(table);
        let (stride, records) = (self.stride(&descriptor)?, self.records(&descriptor)?);
        // A scalar load's range is the buffer's size: the records, times the stride if any.
        let zero = self.constant(0)?;
        let raw = self.compare_values(Domain::Unsigned, EQUAL, stride, zero)?;
        let product = self.binary(BinaryOp::Multiply, stride, records)?;
        let size = self.select(raw, records, product)?;
        let entries = self.with(BinaryOp::ShiftRightLogical, size, shift)?;
        let inside = self.compare_values(Domain::Unsigned, LESS, entry, entries)?;
        Ok(Some((table, self.select(inside, entry, entries)?)))
    }
}
