//! A guest dword read through a pointer in VGPRs (`ValueKind::GuestWord`), by the guest map
//! (`constants::guest_map`): the GiB's directory entry, then the granule's slot. An imported
//! granule is read by its device address (`PhysicalStorageBuffer`, the address bitcast from
//! two words: no `Int64`), its read bit set unless set already. Any other lane loads the map's
//! spare word, reads 0, and ORs `WANTED` (with its slot's wanted bit) or `UNMAPPED` into the
//! status. Every lane loads something valid, so the load needs no branch.

use rspirv::dr::Operand;
use rspirv::spirv::{MemoryAccess, Op, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::constants::DWORD_BYTES;
use crate::constants::guest_map::{
    DIRECTORY, DIRECTORY_ENTRIES, GIB_SHIFT, GRANULE_SHIFT, GRANULES_PER_GIB, SLOT_COUNT, SLOTS,
    SPARE_ADDRESS, STATUS, UNMAPPED, UNRULED, WANTED,
};
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    /// The slot of the granule at `high:low`, 0 when its GiB has no view (the map always has
    /// slot 0), and whether it has one.
    fn guest_slot(&mut self, low: Word, high: Word) -> Result<(Word, Word), Error> {
        // The GiB, inside the directory when the high word is.
        let (two, gib_shift) = (self.uint(u32::BITS - GIB_SHIFT), self.uint(GIB_SHIFT));
        let gib = self.op(Op::ShiftLeftLogical, high, two)?;
        let below = self.op(Op::ShiftRightLogical, low, gib_shift)?;
        let gib = self.op(Op::BitwiseOr, gib, below)?;
        let span = self.uint(DIRECTORY_ENTRIES >> (u32::BITS - GIB_SHIFT));
        let inside = self.test(Op::ULessThan, high, span)?;
        let zero = self.uint(0);
        let gib = self.pick(inside, gib, zero)?;
        let directory = self.uint(DIRECTORY);
        let at = self.op(Op::IAdd, directory, gib)?;
        let entry = self.map_word(at)?;
        let listed = self.test(Op::INotEqual, entry, zero)?;
        let viewed = self.test(Op::LogicalAnd, inside, listed)?;
        let (granule_shift, mask) = (self.uint(GRANULE_SHIFT), self.uint(GRANULES_PER_GIB - 1));
        let granule = self.op(Op::ShiftRightLogical, low, granule_shift)?;
        let granule = self.op(Op::BitwiseAnd, granule, mask)?;
        let one = self.uint(1);
        let first = self.op(Op::ISub, entry, one)?;
        let slot = self.op(Op::IAdd, first, granule)?;
        Ok((self.pick(viewed, slot, zero)?, viewed))
    }

    /// The dword at `device + (low & granule)`, or 0 with the spare word read when not
    /// `imported`.
    fn guest_read(
        &mut self,
        (device_low, device_high): (Word, Word),
        low: Word,
        imported: Word,
    ) -> Result<Word, Error> {
        let word = self.types.word;
        let granule_mask = self.uint((1 << GRANULE_SHIFT) - 1);
        let inside_granule = self.op(Op::BitwiseAnd, low, granule_mask)?;
        let pair = self.builder.type_struct([word, word]);
        let sum = self
            .builder
            .i_add_carry(pair, None, device_low, inside_granule);
        let sum = sum.map_err(backend_error)?;
        let sum_low =
            (self.builder.composite_extract(word, None, sum, [0])).map_err(backend_error)?;
        let carry =
            (self.builder.composite_extract(word, None, sum, [1])).map_err(backend_error)?;
        let sum_high = self.op(Op::IAdd, device_high, carry)?;
        let (spare_low, spare_high) = (self.uint(SPARE_ADDRESS), self.uint(SPARE_ADDRESS + 1));
        let (spare_low, spare_high) = (self.map_word(spare_low)?, self.map_word(spare_high)?);
        let address_low = self.pick(imported, sum_low, spare_low)?;
        let address_high = self.pick(imported, sum_high, spare_high)?;
        let vector = self.builder.type_vector(word, 2);
        let address = self
            .builder
            .composite_construct(vector, None, [address_low, address_high]);
        let address = address.map_err(backend_error)?;
        let physical = StorageClass::PhysicalStorageBuffer;
        let pointer_type = self.builder.type_pointer(None, physical, word);
        let pointer = (self.builder.bitcast(pointer_type, None, address)).map_err(backend_error)?;
        let aligned = [Operand::LiteralBit32(DWORD_BYTES as u32)];
        let read = self
            .builder
            .load(word, None, pointer, Some(MemoryAccess::ALIGNED), aligned);
        let zero = self.uint(0);
        self.pick(imported, read.map_err(backend_error)?, zero)
    }

    /// Emits value `index`: the guest dword at `high:low`. With `guard` (`GuestBufferWord`),
    /// a lane where `inside` is false reads nothing, marks nothing and gets 0, and one where
    /// `unruled` is true sets `UNRULED`.
    pub(super) fn guest_word(
        &mut self,
        index: usize,
        [low, high]: [ValueId; 2],
        guard: Option<(ValueId, ValueId)>,
    ) -> Result<(), Error> {
        let (low, high) = (self.id(low)?, self.id(high)?);
        let (slot, viewed) = self.guest_slot(low, high)?;
        let (viewed, inside) = match guard {
            None => (viewed, None),
            Some((inside, unruled)) => {
                let (inside, unruled) = (self.id(inside)?, self.id(unruled)?);
                let (flag, status) = (self.uint(UNRULED), self.uint(STATUS));
                let status = self.map_pointer(status)?;
                self.or_when(unruled, status, flag)?;
                (self.test(Op::LogicalAnd, viewed, inside)?, Some(inside))
            }
        };
        let (slots, one, zero) = (self.uint(SLOTS), self.uint(1), self.uint(0));
        let twice = self.op(Op::IAdd, slot, slot)?;
        let at = self.op(Op::IAdd, slots, twice)?;
        let device_low = self.map_word(at)?;
        let at = self.op(Op::IAdd, at, one)?;
        let device_high = self.map_word(at)?;
        let either = self.op(Op::BitwiseOr, device_low, device_high)?;
        let present = self.test(Op::INotEqual, either, zero)?;
        let imported = self.test(Op::LogicalAnd, viewed, present)?;
        let value = self.guest_read((device_low, device_high), low, imported)?;
        self.ids[index] = Some(value);
        // The slot's bit: read when imported and not yet set; wanted, or unmapped, otherwise.
        let (five, thirty_one) = (self.uint(5), self.uint(u32::BITS - 1));
        let bit_word = self.op(Op::ShiftRightLogical, slot, five)?;
        let bit = self.op(Op::BitwiseAnd, slot, thirty_one)?;
        let bit = self.op(Op::ShiftLeftLogical, one, bit)?;
        let count = self.uint(SLOT_COUNT);
        let count = self.map_word(count)?;
        let twice = self.op(Op::IAdd, count, count)?;
        let read_bits = self.op(Op::IAdd, slots, twice)?;
        let read_at = self.op(Op::IAdd, read_bits, bit_word)?;
        let held = self.map_word(read_at)?;
        let held = self.op(Op::BitwiseAnd, held, bit)?;
        let unset = self.test(Op::IEqual, held, zero)?;
        let mark = self.test(Op::LogicalAnd, imported, unset)?;
        let read_pointer = self.map_pointer(read_at)?;
        self.or_when(mark, read_pointer, bit)?;
        let boolean = self.builder.type_bool();
        let not_imported = self.builder.logical_not(boolean, None, imported);
        let not_imported = not_imported.map_err(backend_error)?;
        let (wanted, unmapped) = (self.uint(WANTED), self.uint(UNMAPPED));
        let flag = self.pick(viewed, wanted, unmapped)?;
        let status = self.uint(STATUS);
        let status = self.map_pointer(status)?;
        let missed = match inside {
            Some(inside) => self.test(Op::LogicalAnd, not_imported, inside)?,
            None => not_imported,
        };
        self.or_when(missed, status, flag)?;
        let rounded = self.op(Op::IAdd, count, thirty_one)?;
        let rounded = self.op(Op::ShiftRightLogical, rounded, five)?;
        let wanted_bits = self.op(Op::IAdd, read_bits, rounded)?;
        let wanted_at = self.op(Op::IAdd, wanted_bits, bit_word)?;
        let wanted_pointer = self.map_pointer(wanted_at)?;
        let want = self.test(Op::LogicalAnd, not_imported, viewed)?;
        self.or_when(want, wanted_pointer, bit)
    }
}
