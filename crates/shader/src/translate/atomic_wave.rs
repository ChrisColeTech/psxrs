//! A wave's ordered atomic adds as one block (D3, lead decision for `df95c20b`, docs/waves/
//! S1.md): GCN applies a wave's `buffer_atomic_add` with `glc` as one update per address, the
//! lanes finding the counter plus the lower lanes' adds there, so a wave's slots are one
//! contiguous block; between waves the order is the device's (any order is one the console
//! may run). A wave of 64 is two subgroups here: each half reads the other half's keys and
//! values (`SubgroupOp::OtherHalf`, one exchange), so every lane sums over the whole wave; the
//! wave's lowest lane at an address adds the wave's total there, and each lane finds that
//! add's result plus the lower lanes' values.

use crate::constants::{COMPARE_EQUAL, WAVE32_LANES};
use crate::model::{BinaryOp, Domain, Error, SubgroupOp, ValueId, ValueKind};
use crate::translate::Translator;

/// What a lane needs from the other half of its wave: the sum of that half's values at its
/// key, whether any of that half's lanes has its key, and the lowest such lane there.
pub(super) struct OtherHalf {
    pub sum: ValueId,
    pub any: ValueId,
    pub lowest: ValueId,
}

impl Translator<'_> {
    /// `value` as the invocation at this subgroup lane in the other half of the wave has it.
    pub(super) fn other_half(&mut self, value: ValueId) -> Result<ValueId, Error> {
        self.word(ValueKind::Subgroup(SubgroupOp::OtherHalf, value))
    }

    /// This lane's sums of the lower and higher lanes' values at its key over the whole wave
    /// (from its own half's, `lower` and `higher`, and the other half's), whether the wave's
    /// lowest lane there is in this half, and the other half's sums. `upper`: this lane is in
    /// the wave's high half.
    pub(super) fn whole_wave_sums(
        &mut self,
        (key, mine): (ValueId, ValueId),
        (lower, higher): (ValueId, ValueId),
        upper: ValueId,
    ) -> Result<(ValueId, ValueId, ValueId, OtherHalf), Error> {
        let other = self.other_half_sums(key, mine)?;
        let (below, above) = (
            self.binary(BinaryOp::Add, lower, other.sum)?,
            self.binary(BinaryOp::Add, higher, other.sum)?,
        );
        let lower = self.select(upper, below, lower)?;
        let higher = self.select(upper, higher, above)?;
        let led = self.and(upper, other.any)?;
        let leads = self.not(led)?;
        Ok((lower, higher, leads, other))
    }

    /// The other half's lanes at `key` (`OtherHalf`'s fields), from its keys and values.
    pub(super) fn other_half_sums(
        &mut self,
        key: ValueId,
        value: ValueId,
    ) -> Result<OtherHalf, Error> {
        let (keys, values) = (self.other_half(key)?, self.other_half(value)?);
        let zero = self.constant(0)?;
        let (mut sum, mut any, mut lowest) = (zero, self.flag(false)?, zero);
        // From the highest lane down, so the last lane taken is the lowest.
        for lane in (0..WAVE32_LANES).rev() {
            let index = self.constant(lane)?;
            let theirs = self.shuffle(keys, index)?;
            let same = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, theirs, key)?;
            let added = self.shuffle(values, index)?;
            let added = self.select(same, added, zero)?;
            sum = self.binary(BinaryOp::Add, sum, added)?;
            any = self.or(any, same)?;
            lowest = self.select(same, index, lowest)?;
        }
        Ok(OtherHalf { sum, any, lowest })
    }
}
