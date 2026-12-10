//! Same-address stores in a gfx7 dispatch (D2; L-1, docs/waves/W2c.md §4): the last active
//! lane of the wave wins, as in the wave model (`wave/emit/order.rs`). A wave of 64 is two
//! subgroups of 32 here, and the device stores in its own order. **Apart by proof**: an
//! address that is the thread's numbers times constant factors plus a part the group shares,
//! each factor stepping over the smaller ones' reach (`thread_address.rs` `apart`), needs
//! nothing. **Ordered** otherwise: a lane keeps its store only when no higher lane of its
//! subgroup stores at the same first byte (read through the subgroup); the low half stores,
//! the group meets at a barrier, the high half stores; the loops around turn together.

use std::collections::HashMap;

use super::Translator;
use crate::constants::{COMPARE_EQUAL, COMPARE_GREATER, COMPARE_LESS, WAVE32_LANES, WAVE64_LANES};
use crate::model::{
    BinaryOp, Domain, Error, Generation, Input, Instruction, Operation, ShaderStage, SharedOp,
    ValueId, ValueKind,
};

/// How deep a sum is followed.
const DEPTH: u32 = 64;
/// The largest right shift followed, and the reach a sum so shifted is exact in.
const SHIFT: u32 = 8;
const REACH: u64 = 1 << (32 - SHIFT);
/// The key of a lane that doesn't store: past any binding and any LDS.
const NO_KEY: u32 = u32::MAX;

type Factors = Option<[u32; 3]>;

impl Translator<'_> {
    /// Each of the thread's x, y and z numbers' factor in `value`, when it is such a sum plus a
    /// part the whole group shares.
    fn lane_factors(
        &self,
        value: ValueId,
        depth: u32,
        seen: &mut HashMap<ValueId, Factors>,
    ) -> Result<Factors, Error> {
        if let Some(found) = seen.get(&value) {
            return Ok(*found);
        }
        let constant = |id: ValueId| match self.program.value(id).map(|it| &it.kind) {
            Ok(ValueKind::Constant(word)) => Some(*word),
            _ => None,
        };
        let scale = |factors: Factors, by: Option<u32>| {
            factors
                .zip(by)
                .map(|(it, by)| it.map(|f| f.wrapping_mul(by)))
        };
        let kind = self.program.value(value)?.kind.clone();
        let found = match kind {
            _ if depth == 0 => None,
            ValueKind::Input(Input::ThreadId(axis)) if axis < 3 => {
                let mut factors = [0; 3];
                factors[usize::from(axis)] = 1;
                Some(factors)
            }
            ValueKind::Binary { op, left, right } => match op {
                BinaryOp::Add | BinaryOp::Subtract => {
                    let a = self.lane_factors(left, depth - 1, seen)?;
                    let b = self.lane_factors(right, depth - 1, seen)?;
                    let join = |x: u32, y: u32| match op {
                        BinaryOp::Add => x.wrapping_add(y),
                        _ => x.wrapping_sub(y),
                    };
                    a.zip(b).map(|(a, b)| [0, 1, 2].map(|i| join(a[i], b[i])))
                }
                BinaryOp::Multiply if constant(right).is_some() => {
                    scale(self.lane_factors(left, depth - 1, seen)?, constant(right))
                }
                BinaryOp::Multiply if constant(left).is_some() => {
                    scale(self.lane_factors(right, depth - 1, seen)?, constant(left))
                }
                BinaryOp::ShiftLeft if constant(right).is_some() => {
                    let by = constant(right).map(|k| 1_u32.wrapping_shl(k));
                    scale(self.lane_factors(left, depth - 1, seen)?, by)
                }
                // Exact when every factor is a multiple of 2^k: the low k bits are the shared
                // part's alone, so the sum shifts as its parts do (modulo 2^(32-k)).
                BinaryOp::ShiftRightLogical if constant(right).is_some_and(|k| k <= SHIFT) => {
                    let k = constant(right).unwrap_or_default();
                    let factors = self.lane_factors(left, depth - 1, seen)?;
                    let whole = |it: &[u32; 3]| it.iter().all(|f| f.trailing_zeros() >= k);
                    factors.filter(whole).map(|it| it.map(|f| f >> k))
                }
                _ => self.same_in_group(value)?.then_some([0; 3]),
            },
            _ => self.same_in_group(value)?.then_some([0; 3]),
        };
        seen.insert(value, found);
        Ok(found)
    }

    /// Whether `bytes` bytes at `address` are apart in every thread of the group.
    pub(in crate::translate) fn lanes_apart(
        &self,
        address: ValueId,
        bytes: u64,
    ) -> Result<bool, Error> {
        let Some(factors) = self.lane_factors(address, DEPTH, &mut HashMap::new())? else {
            return Ok(false);
        };
        let counts = self.binary.registers.workgroup_size;
        let mut axes: Vec<(u64, u64)> = (factors.into_iter().zip(counts))
            .filter(|(_, count)| *count > 1)
            .map(|(factor, count)| (factor.into(), count.into()))
            .collect();
        axes.sort_unstable();
        let mut reached = bytes;
        for (factor, count) in axes {
            if factor < reached {
                return Ok(false);
            }
            reached = factor.saturating_mul(count - 1).saturating_add(reached);
        }
        Ok(reached <= REACH)
    }

    /// Whether a higher invocation of this subgroup that stores has `key`'s value.
    fn later_lane_same(&mut self, key: ValueId) -> Result<ValueId, Error> {
        let here = self.subgroup_lane()?;
        let mut later = self.flag(false)?;
        for step in 1..WAVE32_LANES {
            let there = self.with(BinaryOp::Add, here, step)?;
            let lanes = self.constant(WAVE32_LANES)?;
            let inside = self.compare_values(Domain::Unsigned, COMPARE_LESS, there, lanes)?;
            let index = self.with(BinaryOp::And, there, WAVE32_LANES - 1)?;
            let theirs = self.shuffle(key, index)?;
            let same = self.compare_values(Domain::Unsigned, COMPARE_EQUAL, theirs, key)?;
            let both = self.and(inside, same)?;
            later = self.or(later, both)?;
        }
        Ok(later)
    }

    /// Emits a store of `bytes` bytes at `address` (the instruction's first byte) through
    /// `store`, given the lane's guard: once where no ordering is needed, else ordered (the
    /// module's doc).
    pub(in crate::translate) fn ordered_store(
        &mut self,
        instruction: &Instruction,
        (address, bytes): (ValueId, u64),
        mut store: impl FnMut(&mut Self, ValueId) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let on = self.lane()?;
        let registers = &self.binary.registers;
        let wave = self.binary.generation == Generation::Gfx7
            && self.binary.stage == ShaderStage::Compute
            && registers.wave_size == WAVE64_LANES;
        let threads: u32 = registers.workgroup_size.iter().product();
        if !wave || threads < 2 || self.known(on) == Some(false) {
            return store(self, on);
        }
        if self.lanes_apart(address, bytes)? {
            return store(self, on);
        }
        self.lanes_together(instruction, false)?;
        let none = self.constant(NO_KEY)?;
        let key = self.select(on, address, none)?;
        let later = self.later_lane_same(key)?;
        let last = self.not(later)?;
        let keep = self.and(on, last)?;
        if threads <= WAVE32_LANES {
            return store(self, keep);
        }
        let place = self.lane_place(instruction)?;
        let half = self.constant(WAVE32_LANES)?;
        let at_least = COMPARE_GREATER | COMPARE_EQUAL;
        let upper = self.compare_values(Domain::Unsigned, at_least, place, half)?;
        let lower = self.not(upper)?;
        let first = self.and(keep, lower)?;
        store(self, first)?;
        self.barrier(instruction, true)?;
        let second = self.and(keep, upper)?;
        store(self, second)
    }

    /// An LDS store of `value` at `dword`, ordered as a buffer store is (the wave model keys
    /// each LDS dword alike, `wave/emit/lds.rs`).
    pub(in crate::translate) fn ordered_shared_store(
        &mut self,
        instruction: &Instruction,
        dword: ValueId,
        value: ValueId,
    ) -> Result<(), Error> {
        self.check_effect(instruction)?;
        self.ordered_store(instruction, (dword, 1), |this, lane| {
            let guard = (this.known(lane) != Some(true)).then_some(lane);
            this.program.block.push(Operation::Shared {
                op: SharedOp::Store,
                dword,
                value,
                guard,
                result: None,
                gds: false,
            });
            Ok(())
        })
    }
}
