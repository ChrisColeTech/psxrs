//! Loads after stores. A module is emitted in stretches. The start and the end of a loop each
//! begin a new one, and within a stretch every value comes before the first effect
//! (`backend/spirv/loops.rs`, `region`). So a load that follows a store in its stretch would
//! run before the store, and could read what the memory held before.
//!
//! Branches don't end a stretch: they become predicates. So the store and the load may be in
//! different blocks, even two that no lane runs both of, and all of these are refused. A store
//! in an earlier stretch, or in an earlier turn of the loop, has run by the time of the load.
//!
//! **An image read in a dispatch** may follow a store to another image: a dispatch's check
//! refuses any store whose memory overlaps anything the dispatch loads
//! (`model/dispatch_races.rs`, `check_overlaps`), so running the read first reads the same
//! texels. A read of an image the stretch stored to is still refused. **A buffer load in a
//! dispatch** through the V# the stretch stored through is left to the dispatch's check: it
//! is kept only where the dword it reads is provably apart from every store's place
//! (`model/dispatch_own_dwords.rs`, `Program::reordered`).

use super::Translator;
use crate::constants::FIELD_ORDER;
use crate::model::{
    Error, Instruction, Operation, ShaderStage, Value, ValueId, ValueKind, writes_memory,
};

/// The image a texel read or a sample reads.
fn image_read(value: &Value) -> Option<ValueId> {
    match value.kind {
        ValueKind::Sample { image, .. } | ValueKind::Texel { image, .. } => Some(image),
        _ => None,
    }
}

/// Memory that is read while the module runs. User data and table words aren't here: the draw
/// or dispatch copies them before it starts. A vertex input may be read before that too, so
/// it counts.
fn reads_memory(value: &Value) -> bool {
    matches!(
        value.kind,
        ValueKind::BufferWord { .. }
            | ValueKind::GuestWord { .. }
            | ValueKind::GuestBufferWord { .. }
            | ValueKind::Sample { .. }
            | ValueKind::Texel { .. }
            | ValueKind::VertexInput { .. }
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
    /// may be the same memory. A compute buffer load through the V# a store used is recorded
    /// in `Program::reordered` instead: the dispatch's check refuses it unless the dword it
    /// reads is provably apart from every store's place. `before` is the `position` at the
    /// start.
    pub(super) fn check_order(
        &mut self,
        instruction: &Instruction,
        before: (usize, usize),
    ) -> Result<(), Error> {
        let added = self.program.values.get(before.0..).unwrap_or_default();
        let earlier = self.program.block.get(self.stretch..before.1);
        let earlier = earlier.unwrap_or_default();
        if !earlier.iter().any(writes_memory) {
            return Ok(());
        }
        let dispatch = self.binary.stage == ShaderStage::Compute;
        let stored = |image: ValueId| {
            let stores = |effect: &Operation| matches!(effect, Operation::StoreTexel { image: to, .. } if *to == image);
            earlier.iter().any(stores)
        };
        let written = |buffer: ValueId| {
            let stores = |effect: &Operation| matches!(effect, Operation::StoreDword { resource, .. } if *resource == buffer);
            earlier.iter().any(stores)
        };
        let mut reordered = Vec::new();
        for (offset, value) in added.iter().enumerate() {
            let ordered = match (image_read(value), &value.kind) {
                (Some(image), _) => dispatch && !stored(image),
                (None, ValueKind::BufferWord { buffer, .. }) if dispatch => {
                    if written(*buffer) {
                        reordered.push(ValueId(before.0 as u32 + offset as u32));
                    }
                    true
                }
                (None, ValueKind::BufferWord { .. }) => false,
                // The run refuses a dispatch whose guest reads meet a binding it stores to
                // (docs/waves/RDNA.md batch 12), so such a read never sees a store.
                (None, ValueKind::GuestWord(_) | ValueKind::GuestBufferWord { .. }) => dispatch,
                (None, _) => !reads_memory(value),
            };
            if !ordered {
                let reason = "a load after a store has no rule";
                return Err(self.error(instruction, FIELD_ORDER, reason));
            }
        }
        self.program.reordered.extend(reordered);
        Ok(())
    }
}
