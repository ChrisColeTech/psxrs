//! Typed buffer access and sub-dword access. A format's data format names its components'
//! count and size (8, 16 or 32 bits, packed in order from bit 0); the number format how a
//! component reads: unorm, snorm, uscaled, sscaled, uint, sint, snorm (`SnormNz`), float
//! (Sea Islands ISA, table 8.6; shadPS4 `video_core/amdgpu/pixel_format.h`). A missing
//! component reads 0, `w` reads 1; the V#'s `dst_sel` picks the components a load returns.
//! A load reads the packed data formats 10_11_11, 11_11_10, 2_10_10_10 and 10_10_10_2
//! (`packed.rs`); a store to one, and any access to the other packed format (15), is
//! reported by name, as `FLAG_FORMAT`.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::buffer::Place;
use super::element_bits::REACH;
use crate::constants::wave::FORMAT_SIZES as SIZES;
use crate::constants::wave::{FLAG_FORMAT, FORMAT_COUNTS as COUNTS, FORMAT_PACKED as PACKED};
use crate::model::Error;

/// The packed data formats a load reads: 6-9.
const READ_PACKED: u32 = 0x3c0;

/// A typed access's format: its component count, component bits (8 for a packed layout, whose
/// widths `packed.rs` gives), number format and data format.
pub(super) struct Format {
    pub count: Word,
    pub bits: Word,
    pub number: Word,
    pub data: Word,
}

impl Emitter<'_> {
    fn nibble(&mut self, table: [u32; 2], index: Word) -> Result<Word, Error> {
        let (eight, seven, four) = (self.u(8), self.u(7), self.u(4));
        let high = self.test(Op::UGreaterThanEqual, index, eight)?;
        let (low_table, high_table) = (self.u(table[0]), self.u(table[1]));
        let word = self.select(high, high_table, low_table)?;
        let at = self.uop(Op::BitwiseAnd, index, seven)?;
        let at = self.uop(Op::IMul, at, four)?;
        let (ty, width) = (self.ty.u32, self.u(4));
        self.op(Op::BitFieldUExtract, ty, &[word, at, width])
    }

    /// The access's format: the instruction's (`tbuffer_*`) or its V#'s.
    pub(super) fn format(&mut self, name: &str, place: &Place) -> Result<Format, Error> {
        let ty = self.ty.u32;
        let (data, number) = match name.starts_with("tbuffer") {
            true => {
                let control = self.instruction().control;
                let crate::model::Control::Buffer(control) = control else {
                    return Err(self.refusal("a typed access without its format"));
                };
                let data = self.u(u32::from(control.data_format));
                (data, self.u(u32::from(control.number_format)))
            }
            false => {
                let (twelve, fifteen, three, four) = (self.u(12), self.u(15), self.u(3), self.u(4));
                let number = self.op(Op::BitFieldUExtract, ty, &[place.word3, twelve, three])?;
                let data = self.op(Op::BitFieldUExtract, ty, &[place.word3, fifteen, four])?;
                (data, number)
            }
        };
        let mut count = self.nibble(COUNTS, data)?;
        let bytes = self.nibble(SIZES, data)?;
        let eight = self.u(8);
        let mut bits = self.uop(Op::IMul, bytes, eight)?;
        // A load reads the packed layouts (`packed.rs`) from the element's one dword.
        let load = name.contains("_load_");
        if load {
            let (ten, two) = self.packed(data)?;
            let (three, four) = (self.u(3), self.u(4));
            count = self.select(two, four, count)?;
            count = self.select(ten, three, count)?;
            let either = self.test(Op::LogicalOr, ten, two)?;
            bits = self.select(either, eight, bits)?;
        }
        let unread = if load { PACKED & !READ_PACKED } else { PACKED };
        // A data format of 0 is "invalid": nothing to read or write, no report.
        let (one, packed) = (self.u(1), self.u(unread));
        let bit = self.uop(Op::ShiftLeftLogical, one, data)?;
        let unsupported = self.uop(Op::BitwiseAnd, bit, packed)?;
        let unsupported = self.nonzero(unsupported)?;
        let active = self.active()?;
        let report = self.test(Op::LogicalAnd, active, unsupported)?;
        let address = place.address;
        self.when(report, |emitter| emitter.report(FLAG_FORMAT, address))?;
        Ok(Format {
            count,
            bits,
            number,
            data,
        })
    }

    pub(super) fn formatted(&mut self, name: &str) -> Result<(), Error> {
        let place = self.place()?;
        let suffix = name.rsplit('_').next().unwrap_or_default();
        if name.contains("byte") || name.contains("short") {
            return self.sub_dword(name, &place);
        }
        let components = match suffix {
            "x" => 1,
            "xy" => 2,
            "xyz" => 3,
            "xyzw" => 4,
            _ => return Err(self.refusal("has no rule in the wave model")),
        };
        let format = self.format(name, &place)?;
        match name.contains("_load_") {
            true => self.format_load(&place, &format, components),
            false => self.format_store(&place, &format, components),
        }
    }

    /// `buffer_load/store_ubyte`, `sbyte`, `ushort`, `sshort`, `byte`, `short`.
    fn sub_dword(&mut self, name: &str, place: &Place) -> Result<(), Error> {
        let bits = if name.contains("byte") { 8 } else { 16 };
        let (three, eight) = (self.u(3), self.u(8));
        let shift = self.uop(Op::BitwiseAnd, place.address.0, three)?;
        let shift = self.uop(Op::IMul, shift, eight)?;
        let width = self.u(bits);
        let inside = self.inside(place, 0)?;
        let data = self.instruction().destination;
        let ty = self.ty.u32;
        if name.contains("_load_") {
            let word = self.guest_load(place.address, inside)?;
            let op = match name.contains("_s") {
                true => Op::BitFieldSExtract,
                false => Op::BitFieldUExtract,
            };
            let value = self.op(op, ty, &[word, shift, width])?;
            let active = self.active()?;
            return self.write_lane(data, value, active);
        }
        let value = self.read(data)?;
        let ones = self.u((1 << bits) - 1);
        let value = self.uop(Op::BitwiseAnd, value, ones)?;
        let value = self.uop(Op::ShiftLeftLogical, value, shift)?;
        let kept = self.uop(Op::ShiftLeftLogical, ones, shift)?;
        let kept = self.op(Op::Not, ty, &[kept])?;
        self.ordered(place.address.0, bits / 8, inside, |emitter, keep| {
            emitter.guest_atomic(Op::AtomicAnd, place.address, (kept, None), keep)?;
            emitter.guest_atomic(Op::AtomicOr, place.address, (value, None), keep)?;
            Ok(())
        })
    }

    /// The element's dwords a format reaches (the rest read 0).
    pub(super) fn element(&mut self, place: &Place, format: &Format) -> Result<[Word; 4], Error> {
        let bits = self.uop(Op::IMul, format.count, format.bits)?;
        // Read where the element lies in its dwords (`element_bits.rs`).
        let (start, shift) = self.element_start(place)?;
        let bits = self.uop(Op::IAdd, bits, shift)?;
        let mut placed = [0; REACH as usize];
        for (index, word) in (0..).zip(placed.iter_mut()) {
            let inside = self.inside_from(place, shift, index)?;
            let first = self.u(index * 32);
            let reached = self.test(Op::ULessThan, first, bits)?;
            let reads = self.test(Op::LogicalAnd, inside, reached)?;
            let address = self.add_bytes(start, index * 4)?;
            *word = self.guest_load(address, reads)?;
        }
        self.words_taken(placed, shift)
    }

    /// Component `index` of an element: its word, and the bit it starts at.
    pub(super) fn component_at(
        &mut self,
        format: &Format,
        index: u32,
    ) -> Result<(Word, Word), Error> {
        let at = self.u(index);
        let start = self.uop(Op::IMul, at, format.bits)?;
        let (five, thirty_one) = (self.u(5), self.u(31));
        let word = self.uop(Op::ShiftRightLogical, start, five)?;
        let bit = self.uop(Op::BitwiseAnd, start, thirty_one)?;
        Ok((word, bit))
    }

    /// The word `index` (0-3) of `words`.
    pub fn pick(&mut self, words: &[Word; 4], index: Word) -> Result<Word, Error> {
        let mut found = words[0];
        for (at, word) in (1..).zip(&words[1..]) {
            let at = self.u(at);
            let here = self.test(Op::IEqual, index, at)?;
            found = self.select(here, *word, found)?;
        }
        Ok(found)
    }
}
