//! Scalar words a lane sees that the wave may not have: a refusal, until scalars follow the
//! wave. The scalar unit writes for the whole wave whenever any lane runs a block, but the
//! translator follows one lane: a scalar written under a block predicate keeps its old value
//! where that predicate is false (`access.rs` `write`). That is the hardware's value only
//! where the wave didn't run the block either. A lane that was off while other lanes ran the
//! write (a block under `s_cbranch_execz`, or a loop the lane left by EXEC while the wave
//! turned on) reads a value the console's wave never holds. On the device, a loop's turn
//! counter read after lanes left it by EXEC was the lane's own count in 24 lanes of 32, not
//! the wave's (`gpu gfx10_wave_or`, RDNA.md "Successor 13, batch 3").
//!
//! So each such select is kept (`joins`), and a word read from a scalar register is followed
//! through its values: at each kept select, either the reader's predicate implies its
//! condition (the lane ran the write, so it reads what was written: `scalar_seen`), or every
//! part of the condition that the reader's predicate doesn't imply is the wave's (the same in
//! every lane, or the bit an `s_cbranch_scc0/1` took: then where it is false here, the wave
//! didn't run the write). Otherwise the read is refused by name. A loop variable is checked
//! when the loop is recorded: its first value as a lane arriving sees it, its next as a lane
//! that goes round again does. gfx10 only (the PS4's modules are left as they are).

use std::collections::HashSet;

use crate::constants::FIELD_REGISTER;
use crate::model::{
    Error, Generation, Instruction, LogicOp, Operand, SubgroupOp, ValueId, ValueKind,
};
use crate::model::{Loop, ValueType};
use crate::translate::Translator;

/// How many values one check may visit; past it, the read is refused.
const VISITS: usize = 200_000;
const REASON: &str = "the lane may not have run a write the wave ran, so the wave's word may \
                      differ from the lane's (a scalar written where lanes were off)";

impl Translator<'_> {
    fn gfx10_program(&self) -> bool {
        self.binary.generation == Generation::Gfx10
    }

    /// Notes the select a scalar write under a predicate made (`stored`, over `value`).
    pub(in crate::translate) fn note_scalar_join(
        &mut self,
        operand: Operand,
        (value, stored, guard): (ValueId, ValueId, ValueId),
    ) {
        if operand == Operand::ExecLo {
            let writes = &mut self.registers.kept.wave.exec_writes;
            writes.extend([(value, guard), (stored, guard)]);
        }
        let scalar = !matches!(operand, Operand::Vgpr(_) | Operand::Selected(_));
        let made = self.kind_of(stored).is_some_and(
            |kind| matches!(kind, ValueKind::Select { condition, .. } if *condition == guard),
        );
        let word = self.program.values.get(stored.0 as usize);
        let word = word.is_some_and(|it| it.ty == ValueType::U32);
        if self.gfx10_program() && scalar && stored != value && made && word {
            self.registers.kept.wave.joins.insert(stored);
        }
    }

    /// Whether a part of a kept select's condition is the wave's where the reader can't tell.
    fn wave_part(&self, part: ValueId, reader: ValueId) -> Result<bool, Error> {
        if self.implies(reader, part) || self.implies_through_loops(reader, part) {
            return Ok(true);
        }
        // The predicate of a loop being translated holds wherever its body reads: every reader
        // here is inside the loops still open (`implies_through_loops` may not reach it through
        // a long chain of joins).
        if self.frames.iter().any(|frame| frame.entered.0 == part) {
            return Ok(true);
        }
        // The subgroup's answer, the same in every lane (`wave_follow.rs`).
        if let Some(ValueKind::Subgroup(SubgroupOp::Any | SubgroupOp::AnyInWave, _)) =
            self.kind_of(part)
        {
            return Ok(true);
        }
        let negated = match self.kind_of(part) {
            Some(ValueKind::LogicNot { value }) => Some(*value),
            _ => None,
        };
        let kept = &self.registers.kept;
        for taken in [&kept.scc_branches, &kept.wave.vcc_branches] {
            if taken.contains(&part) || negated.is_some_and(|it| taken.contains(&it)) {
                return Ok(true);
            }
        }
        self.same_in_every_lane(part, None)
    }

    /// Whether every part of `condition` is the wave's for `reader`. An AND, an OR or a select
    /// of lane bits is, when each of its operands is: where the reader holds, the parts it
    /// implies are set, and the others are the same in the whole wave.
    fn wave_condition(&self, condition: ValueId, reader: ValueId) -> Result<bool, Error> {
        let mut open = vec![condition];
        while let Some(part) = open.pop() {
            match self.kind_of(part) {
                _ if self.wave_part(part, reader)? => {}
                Some(ValueKind::Logic {
                    op: LogicOp::And | LogicOp::Or,
                    left,
                    right,
                }) => open.extend([*left, *right]),
                Some(kind @ ValueKind::Select { .. }) => open.extend(kind.operands()),
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// Whether `value`, read where `reader` holds, is the wave's.
    fn wave_word(&mut self, value: ValueId, reader: ValueId) -> Result<bool, Error> {
        let mut open = vec![value];
        let mut seen = HashSet::new();
        while let Some(id) = open.pop() {
            let wave = &self.registers.kept.wave;
            if wave.checked.contains(&(id, reader)) || !seen.insert(id) {
                continue;
            }
            if seen.len() > VISITS {
                return Ok(false);
            }
            let kind = self.program.value(id)?.kind.clone();
            match kind {
                ValueKind::Select {
                    condition, if_true, ..
                } if wave.joins.contains(&id) && self.implies_through_loops(reader, condition) => {
                    open.push(if_true);
                }
                ValueKind::Select { condition, .. } if wave.joins.contains(&id) => {
                    if !self.wave_condition(condition, reader)? {
                        return Ok(false);
                    }
                    open.extend(kind.operands());
                }
                // Checked when its loop is recorded.
                ValueKind::Carried => {}
                kind => open.extend(kind.operands()),
            }
        }
        let checked = &mut self.registers.kept.wave.checked;
        checked.extend(seen.into_iter().map(|id| (id, reader)));
        Ok(true)
    }

    /// Refuses a word read from a scalar register (`value`, as the block sees it) that the
    /// wave may hold another value of.
    pub(in crate::translate) fn check_wave_word(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        value: ValueId,
    ) -> Result<(), Error> {
        let word = self.program.value(value)?.ty == ValueType::U32;
        if !self.gfx10_program()
            || !word
            // An SDWA instruction's selected sources were read, and checked, as its sources.
            || matches!(
                operand,
                Operand::Vgpr(_) | Operand::Constant(_) | Operand::Selected(_)
            )
        {
            return Ok(());
        }
        match self.wave_word(value, self.active)? {
            true => Ok(()),
            false => Err(self.error(
                instruction,
                FIELD_REGISTER,
                format!("{operand:?}: {REASON}"),
            )),
        }
    }

    /// The same for a recorded loop's word variables: the first value where the lane arrived,
    /// the next where it goes round again.
    pub(in crate::translate) fn check_wave_loop(
        &mut self,
        header: &Instruction,
        recorded: &Loop,
    ) -> Result<(), Error> {
        let Some(entered) = recorded.carried.first().map(|it| it.initial) else {
            return Ok(());
        };
        for carry in recorded.carried.iter().skip(1) {
            let scalar = self.registers.kept.wave.scalars.contains(&carry.variable);
            if !scalar || self.program.value(carry.variable)?.ty != ValueType::U32 {
                continue;
            }
            let first = self.wave_word(carry.initial, entered)?;
            if !first || !self.wave_word(carry.next, recorded.again)? {
                let reason = format!("a loop variable: {REASON}");
                return Err(self.error(header, FIELD_REGISTER, reason));
            }
        }
        Ok(())
    }
}
