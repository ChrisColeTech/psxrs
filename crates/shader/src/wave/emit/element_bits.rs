//! A typed element where it lies (W-6, docs/waves/S1.md): an element starts at any byte, not
//! only at a dword's first, and its bits run on from there (a 16-bit element of stride 2 at
//! byte 2 is the high half of its dword). Guest memory is read and written by dwords, so the
//! element's four words are moved up by the bits before its first byte in its dword, into the
//! five dwords from that one, and back for a load: GCN's typed accesses address bytes
//! (Sea Islands ISA, MUBUF/MTBUF address `base + offset + index * stride`), as the wave model's
//! byte and short accesses already do (`formats.rs` `sub_dword`), and as the lane path's
//! narrow loads and stores do (`translate/narrow_load.rs`, `narrow_store.rs`).

use rspirv::spirv::{Op, Word};

use super::Emitter;
use super::buffer::Place;
use super::guest::Address;
use crate::model::Error;

/// The dwords an element of up to four words reaches from its first byte's dword.
pub(super) const REACH: u32 = 5;

impl Emitter<'_> {
    /// The dword the element's first byte is in, and the bits before that byte there.
    pub(super) fn element_start(&mut self, place: &Place) -> Result<(Address, Word), Error> {
        let (three, not_three) = (self.u(3), self.u(!3));
        let low = self.uop(Op::BitwiseAnd, place.address.0, not_three)?;
        let byte = self.uop(Op::BitwiseAnd, place.address.0, three)?;
        let shift = self.uop(Op::ShiftLeftLogical, byte, three)?;
        Ok(((low, place.address.1), shift))
    }

    /// Whether dword `index` from the element's first dword holds a byte of the buffer, for
    /// an active lane: the first of the element's bytes in it is inside.
    pub(super) fn inside_from(
        &mut self,
        place: &Place,
        shift: Word,
        index: u32,
    ) -> Result<Word, Error> {
        if index == 0 {
            return self.inside(place, 0);
        }
        let three = self.u(3);
        let byte = self.uop(Op::ShiftRightLogical, shift, three)?;
        let at = self.u(index * 4);
        let at = self.uop(Op::ISub, at, byte)?;
        let offset = self.uop(Op::IAdd, place.offset, at)?;
        let inside = self.test(Op::ULessThan, offset, place.size)?;
        let active = self.active()?;
        self.test(Op::LogicalAnd, active, inside)
    }

    /// `words` (the element's, from its first bit) as they lie in the dwords from its first
    /// byte's: each moved up by `shift`, the bits it pushes out going on into the next.
    pub(super) fn words_placed(
        &mut self,
        words: [Word; 4],
        shift: Word,
    ) -> Result<[Word; REACH as usize], Error> {
        let zero = self.u(0);
        let (thirty_two, none) = (self.u(32), self.test(Op::IEqual, shift, zero)?);
        let back = self.uop(Op::ISub, thirty_two, shift)?;
        let mut placed = [zero; REACH as usize];
        let mut before = zero;
        for (at, word) in words.into_iter().chain([zero]).enumerate() {
            let up = self.uop(Op::ShiftLeftLogical, word, shift)?;
            let carried = self.uop(Op::ShiftRightLogical, before, back)?;
            let carried = self.select(none, zero, carried)?;
            placed[at] = self.uop(Op::BitwiseOr, up, carried)?;
            before = word;
        }
        Ok(placed)
    }

    /// The element's four words from the dwords from its first byte's: `words_placed` undone.
    pub(super) fn words_taken(
        &mut self,
        placed: [Word; REACH as usize],
        shift: Word,
    ) -> Result<[Word; 4], Error> {
        let zero = self.u(0);
        let (thirty_two, none) = (self.u(32), self.test(Op::IEqual, shift, zero)?);
        let back = self.uop(Op::ISub, thirty_two, shift)?;
        let mut words = [zero; 4];
        for (at, word) in words.iter_mut().enumerate() {
            let down = self.uop(Op::ShiftRightLogical, placed[at], shift)?;
            let carried = self.uop(Op::ShiftLeftLogical, placed[at + 1], back)?;
            let carried = self.select(none, zero, carried)?;
            *word = self.uop(Op::BitwiseOr, down, carried)?;
        }
        Ok(words)
    }

    /// Writes an element's `data` under `masks` (each the element's words), only its bits: a
    /// dword it covers whole is stored, one it covers in part is cleared there and set by
    /// atomics, where `keep` and the dword's inside the buffer.
    pub(super) fn store_placed(
        &mut self,
        place: &Place,
        (data, masks): ([Word; 4], [Word; 4]),
        keep: Word,
    ) -> Result<(), Error> {
        let (start, shift) = self.element_start(place)?;
        let data = self.words_placed(data, shift)?;
        let masks = self.words_placed(masks, shift)?;
        for (word, (value, mask)) in (0..).zip(data.into_iter().zip(masks)) {
            let inside = self.inside_from(place, shift, word)?;
            let writes = self.test(Op::LogicalAnd, keep, inside)?;
            let address = self.add_bytes(start, word * 4)?;
            let all = self.u(u32::MAX);
            let full = self.test(Op::IEqual, mask, all)?;
            let some = self.nonzero(mask)?;
            let partial = self.not(full)?;
            let partial = self.test(Op::LogicalAnd, partial, some)?;
            let (whole, part) = (
                self.test(Op::LogicalAnd, writes, full)?,
                self.test(Op::LogicalAnd, writes, partial)?,
            );
            self.guest_store(address, value, whole)?;
            let kept = self.op(Op::Not, self.ty.u32, &[mask])?;
            self.guest_atomic(Op::AtomicAnd, address, (kept, None), part)?;
            self.guest_atomic(Op::AtomicOr, address, (value, None), part)?;
        }
        Ok(())
    }
}
