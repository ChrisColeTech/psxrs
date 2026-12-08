//! The two ends of one translation of a loop body: the header, where the loop variables
//! replace the registers they stand for, and the end, where each variable gets the value its
//! register holds by then and the registers nobody expected to change are found.

use super::Translator;
use super::registers::{Registers, Slot};
use crate::model::{
    Carry, Error, Generation, Loop, Operand, ShaderStage, ValueId, ValueKind, ValueType,
};

/// What `open` set up.
pub(super) struct Opened {
    values: usize,
    effects: usize,
    /// The register file as the body's first instruction sees it.
    registers: Registers,
    /// Each variable's register (`None` for the lane's predicate), the variable and its
    /// first value.
    variables: Vec<(Option<Operand>, ValueId, ValueId)>,
    /// The registers emptied for the body, with what they held.
    emptied: Vec<(Operand, Slot)>,
    /// The turn counter, where scalars follow the wave (`kept_words/wave_follow.rs`).
    turns: Option<(ValueId, ValueId)>,
}

fn index(count: usize) -> Result<u32, Error> {
    u32::try_from(count).map_err(|_| Error::InvalidIr("a loop exceeds u32 indices".into()))
}

impl Opened {
    /// The lane's predicate at the header, as a loop variable, and its first value.
    pub(super) fn active(&self) -> (ValueId, ValueId) {
        let (_, variable, initial) = self.variables[0];
        (variable, initial)
    }
}

impl Translator<'_> {
    /// Starts a loop body: `active` and every register in `carried` become loop variables,
    /// and the registers in `fresh` hold nothing.
    pub(super) fn open(&mut self, carried: &[Operand], fresh: &[Operand]) -> Result<Opened, Error> {
        // The turn counter's first value, made before the loop's values begin.
        let scalars = carried.iter().any(|key| !matches!(key, Operand::Vgpr(_)));
        let first_turn = match scalars && self.follows_wave() {
            true => Some(self.constant(0)?),
            false => None,
        };
        let (values, effects) = (self.program.values.len(), self.program.block.len());
        let active = self
            .program
            .add_value(ValueType::Bool, ValueKind::Carried)?;
        let mut variables = vec![(None, active, self.active)];
        self.active = active;
        let mut emptied = Vec::new();
        for key in fresh {
            if let Some(slot) = self.registers.slot(*key) {
                emptied.push((*key, std::mem::replace(slot, Slot::Undefined)));
            }
        }
        for key in carried {
            let Some(Slot::Value(initial)) = self.registers.slot(*key).cloned() else {
                continue;
            };
            let ty = self.program.value(initial)?.ty;
            let variable = self.program.add_value(ty, ValueKind::Carried)?;
            if !matches!(key, Operand::Vgpr(_)) {
                self.registers.kept.wave.scalars.insert(variable);
            }
            if let Some(slot) = self.registers.slot(*key) {
                *slot = Slot::Value(variable);
            }
            variables.push((Some(*key), variable, initial));
        }
        let turns = match first_turn {
            Some(zero) => Some(self.open_turns(zero)?),
            None => None,
        };
        Ok(Opened {
            values,
            effects,
            registers: self.registers.clone(),
            variables,
            emptied,
            turns,
        })
    }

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
    pub(super) fn close(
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
