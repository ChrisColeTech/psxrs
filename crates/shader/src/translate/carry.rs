//! The two ends of one translation of a loop body: the header, where the loop variables
//! replace the registers they stand for, and the end, where each variable gets the value its
//! register holds by then and the registers nobody expected to change are found.

mod close;

use super::Translator;
use super::registers::{Registers, Slot};
use crate::model::{Error, Operand, ValueId, ValueKind, ValueType};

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
    /// The exit latches (`iterate/latch.rs`): each one's variable and first value, and, once
    /// the body is translated, the value each holds at the end of the turn.
    pub(super) latches: Vec<(ValueId, ValueId)>,
    pub(super) latch_nexts: Vec<ValueId>,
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
    pub(super) fn open(
        &mut self,
        carried: &[Operand],
        fresh: &[Operand],
        latched: usize,
    ) -> Result<Opened, Error> {
        // The turn counter's first value, made before the loop's values begin.
        let scalars = carried.iter().any(|key| !matches!(key, Operand::Vgpr(_)));
        let first_turn = match scalars && self.follows_wave() {
            true => Some(self.constant(0)?),
            false => None,
        };
        // The latches' first value, made before the loop's values begin: no exit taken yet.
        let nothing = match latched > 0 {
            true => Some(self.flag(false)?),
            false => None,
        };
        let (values, effects) = (self.program.values.len(), self.program.block.len());
        let active = self
            .program
            .add_value(ValueType::Bool, ValueKind::Carried)?;
        let mut variables = vec![(None, active, self.active)];
        self.active = active;
        let mut latches = Vec::new();
        for _ in 0..latched {
            let latch = self
                .program
                .add_value(ValueType::Bool, ValueKind::Carried)?;
            latches.extend(nothing.map(|nothing| (latch, nothing)));
        }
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
            latches,
            latch_nexts: Vec::new(),
        })
    }
}
