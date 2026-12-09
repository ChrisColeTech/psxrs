//! What the group's shared memory has done since the last barrier, for the lockstep rule
//! (`shared.rs`).

use std::collections::{BTreeSet, HashMap};

use crate::constants::DWORD_BYTES;
use crate::model::{SharedOp, ValueId};

/// What the shared memory has done since the last barrier, and what the program's accesses
/// are known to be.
#[derive(Clone, Debug, Default)]
pub(super) struct Shared {
    read: bool,
    written: Option<SharedOp>,
    /// Each lane has memory of its own (`shared.rs`).
    pub private: bool,
    /// A base showed that it hasn't: translate again with `private` off.
    pub broken: bool,
    /// The `addtid` bases met so far, in bytes.
    bases: Vec<u32>,
    /// What the end of a loop's body left since its last barrier, by the loop's header: the
    /// next turn starts with it.
    tails: HashMap<usize, (bool, Option<SharedOp>)>,
    /// The last body translated left more than its start assumed: translate it again.
    pub unsettled: bool,
    /// Reads taken to be the same in every lane, as the block's length and the instruction's
    /// offset there: no thread may write shared memory from there to the next group barrier
    /// (`quiet_shared.rs`).
    pub quiet: Vec<(usize, usize)>,
    /// Reads of memory may count as the same in every lane in this pass, and one did: the
    /// program may then write no memory (`unwritten_memory.rs`).
    pub memory: bool,
    pub unwritten: bool,
    /// The group's size when its accesses between two group barriers may each be a thread's
    /// own (`thread_private.rs`), else 0.
    pub threads: u32,
    /// The stretches (by their opening barrier's offset) an earlier pass showed are not.
    pub refused: BTreeSet<usize>,
    /// Stretches this pass shows are not.
    pub failed: BTreeSet<usize>,
    /// Where each of the program's own group barriers is.
    pub marks: Vec<Mark>,
    /// For a select a vector write made under the lane's predicate, the EXEC value it was
    /// made under (`gfx10/lanes/wrote.rs`).
    pub exec_writes: HashMap<ValueId, ValueId>,
    /// A draw's first data-share access, which names the refusal when its LDS isn't each
    /// invocation's own (`shared.rs`).
    pub draw_first: Option<usize>,
}

/// One `s_barrier` of the program: how long the program's values and effects were before it,
/// and its offset, which names the stretch it opens.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    pub values: usize,
    pub effects: usize,
    pub offset: usize,
}

/// Both: a read if either read, and a write that conflicts with both writes.
fn merge(
    one: (bool, Option<SharedOp>),
    other: (bool, Option<SharedOp>),
) -> (bool, Option<SharedOp>) {
    let written = match (one.1, other.1) {
        (Some(a), Some(b)) if a != b => Some(SharedOp::Store),
        (a, b) => a.or(b),
    };
    (one.0 || other.0, written)
}

/// One instruction's access, for the lockstep rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Access {
    Read,
    Write(SharedOp),
}

impl Shared {
    pub fn new(private: bool, memory: bool) -> Self {
        Self {
            private,
            memory,
            ..Self::default()
        }
    }

    /// The offset of the barrier that opened the stretch the translation is in, 0 at the start.
    pub fn stretch(&self) -> usize {
        self.marks.last().map_or(0, |mark| mark.offset)
    }

    /// Each thread's accesses in this stretch are its own, by this pass's assumption.
    pub fn thread_private(&self) -> bool {
        let own = self.threads != 0 && !self.refused.contains(&self.stretch());
        self.private || own
    }

    /// A group barrier of the program, at instruction `offset`, with the program as long as
    /// given. One inside a loop joins the stretch it ends to the one it opens, which the
    /// next turn of the loop reaches.
    pub fn open(&mut self, offset: usize, values: usize, effects: usize, in_loop: bool) {
        if in_loop {
            self.failed.insert(self.stretch());
            self.failed.insert(offset);
        }
        self.marks.push(Mark {
            values,
            effects,
            offset,
        });
    }

    /// What has happened since the last barrier, which a loop's passes put back.
    pub fn since(&self) -> (bool, Option<SharedOp>) {
        (self.read, self.written)
    }

    pub fn restore(&mut self, since: (bool, Option<SharedOp>)) {
        (self.read, self.written) = since;
    }

    /// A loop body starts with what came before it and what the end of a turn leaves.
    pub fn enter_loop(&mut self, header: usize) {
        let tail = self.tails.get(&header).copied().unwrap_or_default();
        let since = merge(self.since(), tail);
        self.restore(since);
    }

    /// Notes what the body's end leaves for the next turn; `unsettled` when that is more
    /// than its start assumed.
    pub fn leave_loop(&mut self, header: usize) {
        let assumed = self.tails.get(&header).copied().unwrap_or_default();
        let tail = merge(assumed, self.since());
        self.unsettled = tail != assumed;
        self.tails.insert(header, tail);
    }

    /// A read after a write, a write after a read, and a write after another kind of write
    /// (two updates of one kind commute; two stores don't).
    pub fn needs_barrier(&self, access: Access) -> bool {
        match access {
            Access::Read => self.written.is_some(),
            Access::Write(op) => {
                let other = |done: SharedOp| done != op || op == SharedOp::Store;
                self.read || self.written.is_some_and(other)
            }
        }
    }

    pub fn note(&mut self, access: Access) {
        match access {
            Access::Read => self.read = true,
            Access::Write(op) => self.written = Some(op),
        }
    }

    /// Notes an `addtid` base, `None` when it isn't known. Two bases let two lanes of a wave
    /// of `lanes` meet when they differ by a multiple of four below `lanes` dwords, or by
    /// anything else that leaves their dwords overlapping.
    pub fn note_base(&mut self, base: Option<u32>, lanes: u32) {
        let Some(base) = base else {
            self.broken |= self.private;
            return;
        };
        let dword = DWORD_BYTES as u32;
        let span = lanes * dword;
        let meets = |other: &u32| {
            let apart = base.abs_diff(*other);
            let reach = if apart.is_multiple_of(dword) {
                span
            } else {
                span + dword
            };
            apart != 0 && apart < reach
        };
        self.broken |= self.private && self.bases.iter().any(meets);
        self.bases.push(base);
    }
}
