//! Loads after stores. A module is emitted in stretches. The start and the end of a loop each
//! begin a new one, and within a stretch every value comes before the first effect
//! (`backend/spirv/loops.rs`, `region`). So a load that follows a store in its stretch would
//! run before the store, and could read what the memory held before.
//!
//! Branches don't end a stretch: they become predicates. So the store and the load may be in
//! different blocks, even two that no lane runs both of, and all of these are refused. A store
//! in an earlier stretch, or in an earlier turn of the loop, has run by the time of the load.

use super::Translator;
use crate::constants::FIELD_ORDER;
use crate::model::{Error, Instruction, Operation, Value, ValueKind};

/// Memory that is read while the module runs. User data and table words aren't here: the draw
/// or dispatch copies them before it starts. A vertex input may be read before that too, so
/// it counts.
fn reads_memory(value: &Value) -> bool {
    matches!(
        value.kind,
        ValueKind::BufferWord { .. }
            | ValueKind::Sample { .. }
            | ValueKind::Texel { .. }
            | ValueKind::VertexInput { .. }
    )
}

/// Every effect but these may write memory, one added later included.
fn writes_memory(operation: &Operation) -> bool {
    !matches!(
        operation,
        Operation::Export { .. } | Operation::Discard { .. } | Operation::End
    )
}

impl Translator<'_> {
    /// How many values and effects there are.
    pub(super) fn position(&self) -> (usize, usize) {
        (self.program.values.len(), self.program.block.len())
    }

    /// A loop starts or ends here.
    pub(super) fn new_stretch(&mut self) {
        self.stretch = self.program.block.len();
    }

    /// Refuses an instruction that loaded from memory after a store in the same stretch. It
    /// may read what the store wrote, and nothing here shows that it doesn't: two bindings
    /// may be the same memory. `before` is the `position` the instruction started at.
    pub(super) fn check_order(
        &self,
        instruction: &Instruction,
        before: (usize, usize),
    ) -> Result<(), Error> {
        let added = self.program.values.get(before.0..).unwrap_or_default();
        let earlier = self.program.block.get(self.stretch..before.1);
        let earlier = earlier.unwrap_or_default();
        if added.iter().any(reads_memory) && earlier.iter().any(writes_memory) {
            let reason = "a load after a store has no rule";
            return Err(self.error(instruction, FIELD_ORDER, reason));
        }
        Ok(())
    }
}
