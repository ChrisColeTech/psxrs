//! Structured loops. An IR loop becomes a header block with `OpLoopMerge`, the body, a
//! continue block that branches back and a merge block. The body always runs and ends with
//! the conditional branch (round again, or out to the merge block), so it dominates the
//! merge block and what it computed last stays usable after the loop. A loop variable is a
//! function-local variable: stored before the loop, loaded at the top of the body, stored at
//! its end.

use std::ops::Range;

use rspirv::spirv::{LoopControl, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::model::{Carry, Error, Loop, Operation, ValueType};

fn span(range: &Range<u32>) -> Range<usize> {
    range.start as usize..range.end as usize
}

impl Emitter<'_> {
    fn carried_type(&mut self, carry: &Carry) -> Result<Word, Error> {
        Ok(match self.program.value(carry.variable)?.ty {
            ValueType::Bool => self.boolean(),
            _ => self.types.word,
        })
    }

    /// One variable per live loop variable, in the function's first block as SPIR-V requires.
    pub(super) fn declare_carried(&mut self) -> Result<(), Error> {
        let program = self.program;
        for carry in program.loops.iter().flat_map(|repeated| &repeated.carried) {
            if !self.is_live(carry.variable.0 as usize) {
                continue;
            }
            let ty = self.carried_type(carry)?;
            let pointer = self.builder.type_pointer(None, StorageClass::Function, ty);
            let variable = self
                .builder
                .variable(pointer, None, StorageClass::Function, None);
            self.carried.insert(carry.variable.0, variable);
        }
        Ok(())
    }

    /// Emits the values and effects of the two ranges in program order: what precedes a
    /// loop, the loop, what follows it. Within a stretch every value comes before the first
    /// effect.
    pub(super) fn region(
        &mut self,
        values: Range<usize>,
        effects: Range<usize>,
    ) -> Result<(), Error> {
        let program = self.program;
        let inside = |repeated: &&Loop| {
            let inner = span(&repeated.values);
            values.start <= inner.start && inner.end <= values.end
        };
        let mut loops: Vec<&Loop> = program.loops.iter().filter(inside).collect();
        loops.sort_by_key(|repeated| repeated.values.start);
        let (mut value, mut effect) = (values.start, effects.start);
        for repeated in loops {
            let (inner, inner_effects) = (span(&repeated.values), span(&repeated.effects));
            // A loop inside the one just emitted.
            if inner.start < value {
                continue;
            }
            self.stretch(value..inner.start, effect..inner_effects.start)?;
            self.repeat(repeated)?;
            (value, effect) = (inner.end, inner_effects.end);
        }
        self.stretch(value..values.end, effect..effects.end)
    }

    /// Values and effects with no loop between them. An effect that values must follow (a
    /// barrier, an update the program reads) splits them: the values made before it, the
    /// effects up to it and it, then the rest.
    fn stretch(&mut self, values: Range<usize>, effects: Range<usize>) -> Result<(), Error> {
        let program = self.program;
        let (mut value, mut effect) = (values.start, effects.start);
        for index in effects.clone() {
            let found = |operation: &Operation| match operation {
                Operation::Shared { result, .. } | Operation::AtomicTexel { result, .. } => *result,
                Operation::StoreDword {
                    update: Some(update),
                    ..
                } => update.result,
                _ => None,
            };
            let split = match program.block.get(index) {
                Some(Operation::Barrier { after, .. }) => *after as usize,
                Some(operation) => match found(operation) {
                    Some(result) => result.0 as usize,
                    None => continue,
                },
                None => continue,
            };
            let split = split.clamp(value, values.end);
            self.values(value..split)?;
            self.effects(effect..index + 1)?;
            (value, effect) = (split, index + 1);
        }
        self.values(value..values.end)?;
        self.effects(effect..effects.end)
    }

    fn repeat(&mut self, repeated: &Loop) -> Result<(), Error> {
        let mut variables = Vec::new();
        for carry in &repeated.carried {
            if let Some(variable) = self.carried.get(&carry.variable.0).copied() {
                let initial = self.id(carry.initial)?;
                self.builder
                    .store(variable, initial, None, [])
                    .map_err(backend_error)?;
                variables.push((carry, variable));
            }
        }
        let builder = &mut self.builder;
        let [header, body, next, merge] = [(); 4].map(|()| builder.id());
        builder.branch(header).map_err(backend_error)?;
        builder.begin_block(Some(header)).map_err(backend_error)?;
        builder
            .loop_merge(merge, next, LoopControl::NONE, [])
            .map_err(backend_error)?;
        builder.branch(body).map_err(backend_error)?;
        builder.begin_block(Some(body)).map_err(backend_error)?;
        for (carry, variable) in &variables {
            let ty = self.carried_type(carry)?;
            let loaded = self
                .builder
                .load(ty, None, *variable, None, [])
                .map_err(backend_error)?;
            self.ids[carry.variable.0 as usize] = Some(loaded);
        }
        // The variables come first in the loop's values and are already loaded.
        let inner = span(&repeated.values);
        self.region(inner.start + 1..inner.end, span(&repeated.effects))?;
        for (carry, variable) in &variables {
            let stored = self.id(carry.next)?;
            self.builder
                .store(*variable, stored, None, [])
                .map_err(backend_error)?;
        }
        let again = self.id(repeated.again)?;
        let builder = &mut self.builder;
        builder
            .branch_conditional(again, next, merge, [])
            .map_err(backend_error)?;
        builder.begin_block(Some(next)).map_err(backend_error)?;
        builder.branch(header).map_err(backend_error)?;
        builder.begin_block(Some(merge)).map_err(backend_error)?;
        Ok(())
    }
}
