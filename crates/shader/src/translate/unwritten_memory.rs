//! A word of memory every lane loads from the same place is the same in every lane when the
//! program writes no memory: no thread of the draw or dispatch changes it, and work outside it
//! that wrote it while it ran would race with the program's own waves on the console too (two
//! waves read it at different times), which a program that works there doesn't do. GTA VI's
//! mesh programs read their meshlet's index that way and take it with `v_readfirstlane_b32`.
//!
//! The place is the same when the load's descriptor, index and offsets are (`gfx10/lanes.rs`
//! asks this module for them). Whether the program writes memory is known once it is
//! translated: one that took a read so and writes memory is translated again without the
//! rule (`start.rs`).

use crate::model::{ValueId, ValueKind, writes_memory};
use crate::translate::Translator;

impl Translator<'_> {
    /// What places a memory read, when `kind` is one and this pass lets such reads count as
    /// the same in every lane: its operands (the resource and the address).
    pub(in crate::translate) fn memory_place(&self, kind: &ValueKind) -> Option<Vec<ValueId>> {
        match kind {
            _ if !self.shared.memory => None,
            ValueKind::BufferWord { .. }
            | ValueKind::GuestWord(_)
            | ValueKind::GuestBufferWord { .. }
            | ValueKind::PointerWord { .. }
            | ValueKind::Texel { .. } => Some(kind.operands()),
            _ => None,
        }
    }

    /// Notes that a read of memory was taken to be the same in every lane.
    pub(in crate::translate) fn note_unwritten(&mut self) {
        self.shared.unwritten = true;
    }

    /// Whether a noted read is in a program that writes memory: translate again without them.
    pub(in crate::translate) fn memory_written(&self) -> bool {
        self.shared.unwritten && self.program.block.iter().any(writes_memory)
    }
}
