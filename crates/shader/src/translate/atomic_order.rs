//! A gfx7 dispatch's `buffer_atomic_add` whose result is read (`glc`), at an address lanes may
//! share: the wave model applies a wave's lanes in lane order, so each lane finds what the
//! lower lanes at its address left (D2's order, docs/waves/W2c.md §4; an append gives each
//! lane its slot so). The device applies them in its own order, so here, in each subgroup of
//! 32, a lane sums the values of the lower lanes at its address (its prefix) and of the
//! higher ones; the lowest lane at the address adds the whole sum, and every lane finds that
//! lane's result plus its prefix. In a group of whole waves of 64 the halves' sums meet so the
//! wave adds once per address (`atomic_wave.rs`, D3); otherwise the low half of the wave adds
//! first, the group meets at a barrier, then the high half adds. Lanes whose addresses are
//! apart by proof (`store_order.rs`) need none of it.

#[path = "atomic_wave.rs"]
mod atomic_wave;

use crate::constants::{COMPARE_EQUAL, COMPARE_GREATER, WAVE32_LANES, WAVE64_LANES};
use crate::model::{
    BinaryOp, Domain, DwordUpdate, Error, Generation, Instruction, Operation, ShaderStage,
    TexelAtomic, ValueId, ValueKind,
};
use crate::translate::Translator;

/// The key of a lane that doesn't add (`store_order.rs`'s).
const NO_KEY: u32 = u32::MAX;
const NOT_LESS: u8 = COMPARE_GREATER | COMPARE_EQUAL;

/// The atomic as `buffer_atomic.rs` would emit it.
pub(super) struct Atomic {
    pub resource: ValueId,
    pub byte: ValueId,
    pub value: ValueId,
    pub guard: ValueId,
    pub update: DwordUpdate,
}

impl Translator<'_> {
    /// Whether this atomic is ordered here (the module's doc).
    pub(super) fn atomic_in_order(&self, atomic: &Atomic) -> Result<bool, Error> {
        let registers = &self.binary.registers;
        let threads: u32 = registers.workgroup_size.iter().product();
        let wave = self.binary.generation == Generation::Gfx7
            && self.binary.stage == ShaderStage::Compute
            && registers.wave_size == WAVE64_LANES
            && threads > 1;
        let adds = atomic.update.op == TexelAtomic::Add && atomic.update.result.is_some();
        Ok(wave && adds && !self.lanes_apart(atomic.byte, 4)?)
    }

    /// `value`'s sum over the lower lanes of the subgroup whose `key` is this lane's, then over
    /// the higher ones, and the lowest such lane (this one when none is lower).
    fn shared_key_sums(
        &mut self,
        key: ValueId,
        value: ValueId,
    ) -> Result<(ValueId, ValueId, ValueId), Error> {
        let here = self.subgroup_lane()?;
        let zero = self.constant(0)?;
        let (mut lower, mut higher, mut lowest) = (zero, zero, here);
        for step in 1..WAVE32_LANES {
            for down in [true, false] {
                let there = match down {
                    true => self.with(BinaryOp::Subtract, here, step)?,
                    false => self.with(BinaryOp::Add, here, step)?,
                };
                let inside = match down {
                    true => self.compare_with(NOT_LESS, here, step)?,
                    false => self.compare_with(COMPARE_GREATER, WAVE32_LANES, there)?,
                };
                let index = self.with(BinaryOp::And, there, WAVE32_LANES - 1)?;
                let theirs = self.shuffle(key, index)?;
                let same = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, theirs, key)?;
                let same = self.and(inside, same)?;
                let added = self.shuffle(value, index)?;
                let added = self.select(same, added, zero)?;
                match down {
                    true => {
                        lower = self.binary(BinaryOp::Add, lower, added)?;
                        lowest = self.select(same, index, lowest)?;
                    }
                    false => higher = self.binary(BinaryOp::Add, higher, added)?,
                }
            }
        }
        Ok((lower, higher, lowest))
    }

    /// `a` compared with the constant `b`, or the constant `a` with `b`.
    fn compare_with(
        &mut self,
        mask: u8,
        a: impl Into<Side>,
        b: impl Into<Side>,
    ) -> Result<ValueId, Error> {
        let side = |it: Side, this: &mut Self| match it {
            Side::Value(id) => Ok(id),
            Side::Word(word) => this.constant(word),
        };
        let (a, b) = (side(a.into(), self)?, side(b.into(), self)?);
        self.compare_values(Domain::Unsigned, mask, a, b)
    }

    /// Emits the ordered atomic and returns what this lane finds.
    pub(super) fn ordered_atomic(
        &mut self,
        instruction: &Instruction,
        atomic: Atomic,
    ) -> Result<ValueId, Error> {
        self.lanes_together(instruction, false)?;
        let on = atomic.guard;
        let none = self.constant(NO_KEY)?;
        let key = self.select(on, atomic.byte, none)?;
        let zero = self.constant(0)?;
        let mine = self.select(on, atomic.value, zero)?;
        let (mut lower, mut higher, lowest) = self.shared_key_sums(key, mine)?;
        let here = self.subgroup_lane()?;
        let place = self.lane_place(instruction)?;
        let upper = self.compare_with(NOT_LESS, place, WAVE32_LANES)?;
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        // Whole waves of 64: one add per wave and address (`atomic_wave.rs`).
        let whole = threads > WAVE32_LANES && threads.is_multiple_of(WAVE64_LANES);
        let (mut leads, mut other) = (self.flag(true)?, None);
        if whole {
            let sums = self.whole_wave_sums((key, mine), (lower, higher), upper)?;
            (lower, higher, leads, other) = (sums.0, sums.1, sums.2, Some(sums.3));
        }
        let first = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, lowest, here)?;
        let first = self.and(first, leads)?;
        let adds = self.and(on, first)?;
        let total = self.binary(BinaryOp::Add, mine, higher)?;
        let mut found = Vec::new();
        for high in [false, true] {
            if whole && high {
                let result = found[0];
                let theirs = self.other_half(result)?;
                let there = other.as_ref().map_or(zero, |it| it.lowest);
                let theirs = self.shuffle(theirs, there)?;
                let own = self.shuffle(result, lowest)?;
                let before = self.select(leads, own, theirs)?;
                let before = self.binary(BinaryOp::Add, before, lower)?;
                return self.select(on, before, zero);
            }
            if high && threads <= WAVE32_LANES {
                break;
            }
            if high {
                self.barrier(instruction, true)?;
            }
            let half = match (whole, high) {
                (true, _) => self.flag(true)?,
                (false, true) => upper,
                (false, false) => self.not(upper)?,
            };
            let guard = self.and(adds, half)?;
            let result = self.word(ValueKind::UpdateResult)?;
            let update = DwordUpdate {
                result: Some(result),
                ..atomic.update
            };
            self.program.block.push(Operation::StoreDword {
                resource: atomic.resource,
                byte_offset: atomic.byte,
                value: total,
                guard: Some(guard),
                update: Some(update),
            });
            found.push(result);
        }
        let result = match found.as_slice() {
            [low, high] => self.select(upper, *high, *low)?,
            [low] => *low,
            _ => return Err(self.untranslated(instruction)),
        };
        let before = self.shuffle(result, lowest)?;
        let before = self.binary(BinaryOp::Add, before, lower)?;
        self.select(on, before, zero)
    }
}

/// A side of `compare_with`.
enum Side {
    Value(ValueId),
    Word(u32),
}

impl From<ValueId> for Side {
    fn from(id: ValueId) -> Self {
        Self::Value(id)
    }
}

impl From<u32> for Side {
    fn from(word: u32) -> Self {
        Self::Word(word)
    }
}
