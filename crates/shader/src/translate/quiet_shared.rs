//! A word of the group's shared memory that every lane reads at the same dword is the same in
//! every lane when no thread writes shared memory between the group barrier before the read
//! and the next one: the barrier makes every earlier write seen by every thread, and nothing
//! changes the word before any thread reads it. GTA VI's mesh programs broadcast the input
//! point that way (lane 0 stores it, `s_barrier`, every lane loads it and
//! `v_readfirstlane_b32` takes it).
//!
//! The read is taken to be such when it is made, outside any loop and with group barriers (not
//! lane-private memory, `shared.rs`); that no write follows it before the next group barrier
//! is checked once the program is translated (`check_quiet`).

use std::collections::HashSet;

use crate::constants::gfx10::FIELD_SHARED;
use crate::model::{Error, Operation, ValueId, ValueKind};
use crate::translate::Translator;

impl Translator<'_> {
    /// Whether a shared word read here may count as the same in every lane.
    pub(in crate::translate) fn quiet_shared(&self) -> bool {
        self.frames.is_empty() && !self.shared.thread_private()
    }

    /// Notes that `value`'s shared reads were taken to be the same in every lane.
    pub(in crate::translate) fn note_quiet(&mut self, value: ValueId, offset: usize) {
        let (mut open, mut seen) = (vec![value], HashSet::new());
        let (mut reads, mut memory) = (false, false);
        while let Some(id) = open.pop() {
            let Some(kind) = self.kind_of(id).filter(|_| seen.insert(id)) else {
                continue;
            };
            reads |= matches!(kind, ValueKind::SharedWord { .. });
            memory |= self.memory_place(kind).is_some();
            open.extend(kind.operands());
        }
        if reads {
            self.shared.quiet.push((self.program.block.len(), offset));
        }
        if memory {
            self.note_unwritten();
        }
    }

    /// Every noted read has no shared write after it before the next group barrier.
    pub(in crate::translate) fn check_quiet(&self) -> Result<(), Error> {
        for &(start, offset) in &self.shared.quiet {
            let after = self.program.block.get(start..).unwrap_or_default();
            let until = after
                .iter()
                .take_while(|it| !matches!(it, Operation::Barrier { group: true, .. }));
            if until
                .into_iter()
                .any(|it| matches!(it, Operation::Shared { .. }))
            {
                let reason = "a shared word read as the same in every lane is written before \
                              the next group barrier";
                return Err(Error::decode(
                    self.binary.generation,
                    offset,
                    FIELD_SHARED,
                    reason,
                ));
            }
        }
        Ok(())
    }
}
