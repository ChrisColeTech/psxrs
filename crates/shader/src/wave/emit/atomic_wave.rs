//! A `buffer_atomic_add` that returns what it found (`glc`) at an address the whole wave
//! shares (`plan.rs`'s `whole_wave_add`): the wave adds once, and its active lanes find one
//! block in lane order, each the counter as it was plus what the lower active lanes add (D3,
//! docs/waves/S1.md). The wave model once added lane by lane, so a wave's two halves of 32
//! took two blocks in the device's order, and another wave's could fall between them.
//!
//! Each half sums its lanes' values below each lane (a scan over the half's shuffles) and
//! writes its total to the exchange words; after the superstep's barrier (`Pull`) lane 0 of
//! the wave adds both totals, gives the low half what it found by shuffle and the high half
//! through a workgroup word, the high half waiting for the low half's count as `order.rs`'s
//! stores do (the low half never waits on the high one).

use rspirv::spirv::{MemorySemantics, Op, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::constants::wave::HALF_LANES;
use crate::model::Error;

/// The exchange word that carries what the wave's add found to the high half.
const FOUND_SLOT: u32 = 3;
/// The shuffle distances of a scan over a half of 32 lanes.
const SCAN_STEPS: [u32; 5] = [1, 2, 4, 8, 16];

impl Emitter<'_> {
    /// This lane's value (0 when inactive), the sum of the half's lanes below it, and the
    /// half's total.
    fn half_sums(&mut self) -> Result<(Word, Word, Word), Error> {
        let data = self.instruction().destination;
        let value = self.read(data)?;
        let active = self.active()?;
        let zero = self.u(0);
        let value = self.select(active, value, zero)?;
        let mut sum = value;
        for step in SCAN_STEPS {
            let step = self.u(step);
            let has = self.test(Op::UGreaterThanEqual, self.lane.sub, step)?;
            let below = self.uop(Op::ISub, self.lane.sub, step)?;
            let from = self.select(has, below, self.lane.sub)?;
            let theirs = self.shuffle(sum, from)?;
            let theirs = self.select(has, theirs, zero)?;
            sum = self.uop(Op::IAdd, sum, theirs)?;
        }
        let last = self.u(HALF_LANES - 1);
        let total = self.shuffle(sum, last)?;
        let below = self.uop(Op::ISub, sum, value)?;
        Ok((value, below, total))
    }

    /// Before the barrier: each half's total to its exchange word (0 the low half's, 1 the
    /// high half's).
    pub(super) fn whole_wave_add_push(&mut self) -> Result<(), Error> {
        let (_, _, total) = self.half_sums()?;
        let zero = self.u(0);
        let writer = self.test(Op::IEqual, self.lane.sub, zero)?;
        let (low, high) = (self.u(0), self.u(1));
        let slot = self.select(self.lane.upper, high, low)?;
        let pointer = self.exchange_at(slot, false)?;
        self.when(writer, |emitter| emitter.store(pointer, total))
    }

    /// After the barrier: lane 0 adds the wave's total once; each active lane finds what it
    /// found plus the values of the wave's lanes below it.
    pub(super) fn whole_wave_add_pull(&mut self) -> Result<(), Error> {
        let (_, below, _) = self.half_sums()?;
        let (low, high) = (self.exchange_word(0, true)?, self.exchange_word(1, true)?);
        let (low, high) = (self.load(low)?, self.load(high)?);
        let total = self.uop(Op::IAdd, low, high)?;
        let place = self.place()?;
        let inside = self.test(Op::ULessThan, place.offset, place.size)?;
        let exec = (self.load(self.var.exec[0])?, self.load(self.var.exec[1])?);
        let any = self.uop(Op::BitwiseOr, exec.0, exec.1)?;
        let any = self.nonzero(any)?;
        let zero = self.u(0);
        let first = self.test(Op::IEqual, self.lane.lane, zero)?;
        let adds = self.test(Op::LogicalAnd, first, any)?;
        let adds = self.test(Op::LogicalAnd, adds, inside)?;
        let found = self.guest_atomic(Op::AtomicIAdd, place.address, (total, None), adds)?;
        // The high half's copy: lane 0 stores it and counts it in the wave's `order` word.
        let stores = self.load(self.var.stores)?;
        let one = self.u(1);
        let stores = self.uop(Op::IAdd, stores, one)?;
        self.store(self.var.stores, stores)?;
        let slot = self.exchange_word(FOUND_SLOT, false)?;
        self.when(first, |emitter| emitter.store(slot, found))?;
        let (scope, semantics) = self.workgroup_semantics(MemorySemantics::RELEASE);
        let b = &mut self.b;
        b.memory_barrier(scope, semantics).map_err(spirv_error)?;
        let order = self.shared_word(self.io.order, self.lane.wave)?;
        self.when(first, |emitter| {
            let b = &mut emitter.b;
            b.atomic_store(order, scope, semantics, stores)
                .map_err(spirv_error)
        })?;
        let upper = self.lane.upper;
        let theirs = self.when_value(upper, Some(zero), |emitter| {
            emitter.wait_for(order, stores)?;
            emitter.load(slot).map(Some)
        })?;
        let theirs = theirs.ok_or_else(|| self.refusal("the high half's add with no value"))?;
        let theirs = self.uop(Op::IAdd, theirs, low)?;
        let own = self.shuffle(found, zero)?;
        let base = self.select(upper, theirs, own)?;
        let result = self.uop(Op::IAdd, base, below)?;
        let result = self.select(inside, result, zero)?;
        let active = self.active()?;
        let data = self.instruction().destination;
        self.write_lane(data, result, active)
    }
}
