//! The end of one translation of a loop body: each variable gets the value its register holds
//! by then, the registers nobody expected to change are found, and the loop is recorded.

use super::{Opened, index};
use crate::model::{Carry, Error, Generation, Loop, Operand, ShaderStage, ValueId};
use crate::translate::Translator;
use crate::translate::registers::{Registers, Slot};

impl Translator<'_> {
    /// Whether a register still holds what it held, now as an IR value: a read turned the
    /// value the hardware loaded at entry into one.
    fn realized(&self, old: Option<&Slot>, new: Option<&Slot>) -> bool {
        let (Some(Slot::Entry(kind)), Some(Slot::Value(id))) = (old, new) else {
            return false;
        };
        self.program
            .value(*id)
            .is_ok_and(|value| value.kind == *kind)
    }

    /// Ends a loop body. Returns the registers that changed without being in `carried` or
    /// `fresh`, and the variables whose register now holds another type (marked `true`).
    /// When there is none the loop is recorded, running again while `again` holds, or, when
    /// the threads of the group must turn it together (`groupable`) and `again` may differ
    /// between them, while any thread of the group has it (`group_again`).
    pub(in crate::translate) fn close(
        &mut self,
        mut opened: Opened,
        again: ValueId,
        (carried, fresh): (&[Operand], &[Operand]),
        groupable: bool,
    ) -> Result<Vec<(Operand, bool)>, Error> {
        let mut changed = Vec::new();
        for key in Registers::names() {
            if carried.contains(&key) || fresh.contains(&key) {
                continue;
            }
            let old = opened.registers.slot(key).cloned();
            let new = self.registers.slot(key).cloned();
            if old != new && !self.realized(old.as_ref(), new.as_ref()) {
                changed.push((key, false));
            }
        }
        let mut carries = Vec::with_capacity(opened.variables.len());
        for (key, variable, initial) in opened.variables {
            let next = match key {
                None => Some(again),
                Some(key) => match self.registers.slot(key) {
                    Some(Slot::Value(next)) => Some(*next),
                    _ => None,
                },
            };
            let ty = self.program.value(variable)?.ty;
            match (key, next) {
                (_, Some(next)) if self.program.value(next)?.ty == ty => carries.push(Carry {
                    variable,
                    initial,
                    next,
                }),
                (Some(key), _) => changed.push((key, true)),
                (None, _) => return Err(Error::InvalidIr("a loop condition is not a bit".into())),
            }
        }
        if !changed.is_empty() {
            return Ok(changed);
        }
        for ((variable, initial), next) in opened.latches.iter().zip(&opened.latch_nexts) {
            carries.push(Carry {
                variable: *variable,
                initial: *initial,
                next: *next,
            });
        }
        let turns = match opened.turns {
            Some((variable, initial)) => {
                let next = self.next_turn(variable)?;
                carries.push(Carry {
                    variable,
                    initial,
                    next,
                });
                Some(next)
            }
            None => None,
        };
        // A register the body was to start without and never wrote keeps what it held.
        for (key, held) in opened.emptied {
            if let Some(slot) = self.registers.slot(key)
                && *slot == Slot::Undefined
            {
                *slot = held;
            }
        }
        // A lane that has left keeps its values through the turns it sits out (its writes are
        // under its predicate), and a turn counter would count them: that loop is not served.
        // Only a gfx10 compute group has the barriers and the numbered threads the vote needs.
        let compute = self.binary.stage == ShaderStage::Compute;
        let groupable = groupable && compute && self.binary.generation == Generation::Gfx10;
        let repeat = match groupable && turns.is_none() && !self.same_in_group(again, &carries)? {
            true => self.group_again(again)?,
            false => again,
        };
        self.program.loops.push(Loop {
            values: index(opened.values)?..index(self.program.values.len())?,
            effects: index(opened.effects)?..index(self.program.block.len())?,
            again: repeat,
            carried: carries,
        });
        if let Some(turns) = turns {
            let scalars: Vec<Operand> = carried
                .iter()
                .copied()
                .filter(|key| !matches!(key, Operand::Vgpr(_)))
                .collect();
            self.wave_after_loop(turns, &scalars)?;
        }
        Ok(changed)
    }
}
