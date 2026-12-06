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
const ENTRY_BYTES: u32 = 1 << ENTRY_SHIFT;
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

    /// The table and the first dword of eight `BufferWord`s at consecutive dwords.
    fn table_words(&self, words: &[ValueId]) -> Option<(ValueId, ValueId)> {
        let mut found = None;
        for (index, word) in (0..).zip(words) {
            let ValueKind::BufferWord { buffer, dword } = self.kind_of(*word)? else {
                return None;
            };
            let (first, step) = self.with_constant(*dword, BinaryOp::Add)?;
            if step != index || found.is_some_and(|it| it != (*buffer, first)) {
                return None;
            }
            found = Some((*buffer, first));
        }
        found
    }

    /// The entry a first dword of `(e << 5) >> 2`, or of `((e << 5) + 32 k) >> 2`, names.
    fn table_entry(&mut self, first: ValueId) -> Result<Option<ValueId>, Error> {
        let Some((bytes, DWORD_SHIFT)) = self.with_constant(first, BinaryOp::ShiftRightLogical)
        else {
            return Ok(None);
        };
        // Scalar writes in this block show as written (`scalar_seen`).
        let bytes = self.scalar_seen(bytes);
        let (shifted, more) = match self.with_constant(bytes, BinaryOp::Add) {
            Some((shifted, more)) if more.is_multiple_of(ENTRY_BYTES) => (shifted, more),
            Some(_) => return Ok(None),
            None => (bytes, 0),
        };
        let shifted = self.scalar_seen(shifted);
        let Some((entry, ENTRY_SHIFT)) = self.with_constant(shifted, BinaryOp::ShiftLeft) else {
            return Ok(None);
        };
        let entry = self.scalar_seen(entry);
        match more {
            0 => Ok(Some(entry)),
            _ => self
                .with(BinaryOp::Add, entry, more / ENTRY_BYTES)
                .map(Some),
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
        let Some((buffer, first)) = self.table_words(&words) else {
            return Ok(None);
        };
        let (Some(entry), Some(table)) = (self.table_entry(first)?, self.table_descriptor(buffer)?)
        else {
            return Ok(None);
        };
        let descriptor = Descriptor::Built(table);
        let (stride, records) = (self.stride(&descriptor)?, self.records(&descriptor)?);
        // A scalar load's range is the buffer's size: the records, times the stride if any.
        let zero = self.constant(0)?;
        let raw = self.compare_values(Domain::Unsigned, EQUAL, stride, zero)?;
        let product = self.binary(BinaryOp::Multiply, stride, records)?;
        let size = self.select(raw, records, product)?;
        let entries = self.with(BinaryOp::ShiftRightLogical, size, ENTRY_SHIFT)?;
        let inside = self.compare_values(Domain::Unsigned, LESS, entry, entries)?;
        let index = self.select(inside, entry, entries)?;
        Ok(Some(ValueKind::TableImage {
            table,
            index,
            shape,
        }))
    }
}
