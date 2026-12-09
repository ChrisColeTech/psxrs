//! The proof that a stretch's shared memory is each thread's own (`shared.rs`).
//!
//! A value is taken as `factor * s + offset` for constants `factor` and `offset` and a number
//! `s` that is the thread's number plus a multiple of the group's size (a thread number masked
//! to a power of two the group divides keeps that: `s` stays the same modulo the group). Two
//! threads' `s` differ, so when every access of a stretch is at such a dword with one nonzero
//! `factor`, and the offsets of the stretch are closer together than `factor`, two threads'
//! dwords can't meet: `factor * (s - s') = offset' - offset` has no solution with `s != s'`.
//!
//! Assumption (ours, not measured): the products don't wrap 32 bits. A thread number past
//! 2^32 / factor would put another thread's dword in range; the group's own numbers and the
//! counts a loop of this shape steps through are far below that.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{BinaryOp, Input, Operation, Program, ShaderBinary, ShaderStage};
use crate::model::{ValueId, ValueKind};
use crate::translate::Translator;

/// `(factor, offset)` of a value.
pub(in crate::translate) type Line = (i64, i64);

/// The group's size when its threads are numbered by `ThreadId(0)` alone and the size is a
/// power of two, else 0.
pub(in crate::translate) fn group_threads(binary: &ShaderBinary) -> u32 {
    let [x, y, z] = binary.registers.workgroup_size;
    let fits = binary.stage == ShaderStage::Compute && y == 1 && z == 1;
    if fits && x.is_power_of_two() { x } else { 0 }
}

pub(in crate::translate) struct Lines<'a> {
    pub(in crate::translate) program: &'a Program,
    pub(in crate::translate) group: i64,
    /// The loop variables being looked into, with the line each is taken to have.
    pub(in crate::translate) assumed: HashMap<ValueId, Line>,
    pub(in crate::translate) seen: HashMap<ValueId, Option<Line>>,
}

fn scale((factor, offset): Line, by: i64) -> Option<Line> {
    Some((factor.checked_mul(by)?, offset.checked_mul(by)?))
}

impl Lines<'_> {
    pub(in crate::translate) fn line(&mut self, id: ValueId) -> Option<Line> {
        if let Some(line) = self
            .assumed
            .get(&id)
            .or(self.seen.get(&id).and_then(Option::as_ref))
        {
            return Some(*line);
        }
        if self.seen.contains_key(&id) {
            return None;
        }
        let found = self.compute(id);
        self.seen.insert(id, found);
        found
    }

    fn compute(&mut self, id: ValueId) -> Option<Line> {
        let kind = self.program.values.get(id.0 as usize)?.kind.clone();
        match kind {
            ValueKind::Constant(word) if i32::try_from(word).is_ok() => Some((0, i64::from(word))),
            ValueKind::Input(Input::ThreadId(0)) => Some((1, 0)),
            // A pixel program's thread number is its device subgroup lane (`translate/wave.rs`
            // `lane_place`), which a draw's private array is indexed by.
            ValueKind::Input(Input::SubgroupLane) => Some((1, 0)),
            ValueKind::Binary { op, left, right } => {
                let (a, b) = (self.line(left)?, self.line(right)?);
                self.binary(op, a, b)
            }
            ValueKind::Select {
                if_true, if_false, ..
            } => {
                let (a, b) = (self.line(if_true)?, self.line(if_false)?);
                self.same_class(a, b)
            }
            ValueKind::Carried => self.carried(id),
            _ => None,
        }
    }

    /// Two lines whose values are the same thread's numbers shifted by whole groups.
    fn same_class(&self, a: Line, b: Line) -> Option<Line> {
        let step = a.0.abs().checked_mul(self.group)?;
        let apart = a.1.checked_sub(b.1)?;
        let alike = match a.0 == b.0 {
            true if step == 0 => apart == 0,
            true => apart % step == 0,
            false => false,
        };
        alike.then_some(a)
    }

    fn binary(&self, op: BinaryOp, a: Line, b: Line) -> Option<Line> {
        let constant = |line: Line| (line.0 == 0).then_some(line.1);
        match op {
            BinaryOp::Add if a.0 == 0 || b.0 == 0 => {
                Some((a.0.checked_add(b.0)?, a.1.checked_add(b.1)?))
            }
            BinaryOp::Multiply => match (constant(a), constant(b)) {
                (_, Some(by)) => scale(a, by),
                (Some(by), _) => scale(b, by),
                _ => None,
            },
            BinaryOp::ShiftLeft => scale(a, 1_i64.checked_shl(u32::try_from(constant(b)?).ok()?)?),
            BinaryOp::ShiftRightLogical => {
                let by = 1_i64.checked_shl(u32::try_from(constant(b)?).ok()?)?;
                let whole = a.0 >= 0 && a.1 >= 0 && a.0 % by == 0;
                whole.then_some((a.0 / by, a.1 / by))
            }
            BinaryOp::And => {
                let width = constant(b)?.checked_add(1)?;
                let low_bits = width & (width - 1) == 0 && width > 0;
                match a {
                    (0, word) => low_bits.then_some((0, word & (width - 1))),
                    (1, 0) => (low_bits && width % self.group == 0).then_some(a),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// A loop variable whose first value and every next one are the same thread's number
    /// shifted by whole groups.
    fn carried(&mut self, id: ValueId) -> Option<Line> {
        let carry = (self.program.loops.iter())
            .flat_map(|found| &found.carried)
            .find(|carry| carry.variable == id)
            .copied()?;
        let first = self.line(carry.initial)?;
        if first.0 == 0 {
            return None;
        }
        // What is found while the variable is taken to be `first` stands only if it is.
        let before = self.seen.clone();
        self.assumed.insert(id, first);
        let next = self.line(carry.next);
        self.assumed.remove(&id);
        let held = next.and_then(|next| self.same_class(first, next));
        if held.is_none() {
            self.seen = before;
        }
        held.map(|_| first)
    }

    /// Whether the dwords are one thread's own each.
    fn alone(&mut self, dwords: &[ValueId]) -> bool {
        let lines: Option<Vec<Line>> = dwords.iter().map(|id| self.line(*id)).collect();
        let Some(lines) = lines else { return false };
        let factor = lines.first().map_or(0, |line| line.0);
        let offsets = lines.iter().map(|line| line.1);
        let (low, high) = (offsets.clone().min(), offsets.max());
        let apart = high.zip(low).map_or(0, |(high, low)| high - low);
        factor > 0 && lines.iter().all(|line| line.0 == factor) && apart < factor
    }
}

impl Translator<'_> {
    /// The stretches whose accesses are not each thread's own, added to `shared.failed`.
    pub(in crate::translate) fn check_threads(&mut self) {
        let group = i64::from(self.shared.threads);
        if group == 0 {
            return;
        }
        let marks = &self.shared.marks;
        let mut found: BTreeMap<usize, Vec<ValueId>> = BTreeMap::new();
        for (place, operation) in self.program.block.iter().enumerate() {
            if let Operation::Shared { dword, .. } = operation {
                let mark = marks.iter().rev().find(|mark| mark.effects <= place);
                let key = mark.map_or(0, |mark| mark.offset);
                found.entry(key).or_default().push(*dword);
            }
        }
        for (place, value) in self.program.values.iter().enumerate() {
            if let ValueKind::SharedWord { dword } = value.kind {
                let mark = marks.iter().rev().find(|mark| mark.values <= place);
                let key = mark.map_or(0, |mark| mark.offset);
                found.entry(key).or_default().push(dword);
            }
        }
        let mut lines = Lines {
            program: &self.program,
            group,
            assumed: HashMap::new(),
            seen: HashMap::new(),
        };
        let open = |key: &usize| !self.shared.refused.contains(key);
        let failed: BTreeSet<usize> = found
            .into_iter()
            .filter(|(key, _)| open(key))
            .filter(|(_, dwords)| !lines.alone(dwords))
            .map(|(key, _)| key)
            .collect();
        self.shared.failed.extend(failed);
    }
}
