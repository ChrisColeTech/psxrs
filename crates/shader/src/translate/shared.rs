//! The group's shared memory (LDS) and its barriers.
//!
//! **The lockstep rule.** A wave's lanes run each instruction together: every lane's write of
//! one instruction has happened before any lane's read of a later one, and every lane's read
//! before any lane's later write. Here each lane is a thread of its own, so the module puts a
//! group barrier wherever the program reads what it may have written, or writes what it may
//! have read, since the last one: after a store, a load; after a load, a store; after one
//! update, another kind of update or a store. Two updates of one kind commute and need none.
//! A barrier is stronger than a wave's lockstep (it waits for the other waves of the group
//! too), which can only remove a race the program has on the console.
//!
//! A barrier also orders the thread's own accesses: a module computes a stretch's values
//! before its effects (`order.rs`), and a barrier begins a new stretch.
//!
//! **Memory only one lane uses.** When the group is one wave and every access is
//! `ds_*_addtid_b32` from a known base, no two lanes can meet, so the barriers order only the
//! thread's own accesses (`Barrier { group: false }`). A base that isn't known, or two bases
//! that let two lanes meet, makes the translation start again without this (`translate`).
//!
//! **Memory a thread uses alone** (`thread_private.rs`). Between two of the program's own
//! barriers, when every access is at a dword that is the thread's number times one factor plus
//! an offset, with the offsets closer than the factor, no two threads' dwords meet whatever the
//! group's size, and the same barriers order only the thread's own accesses. The stretch is
//! assumed to be so while it is translated and checked once the program is; one that is not is
//! translated again with group barriers (`start.rs`).
//!
//! **Where a barrier may be.** Branches become predicates, so every thread meets every
//! barrier, as every wave of a group does on the console. A loop turns once per thread, so a
//! loop with a group barrier must turn as often in every thread of the group: its condition
//! must be the same in the whole group (`same_in_group`), or the loop is refused.

#[path = "draw_shared.rs"]
pub(super) mod draw_shared;
#[path = "thread_private.rs"]
pub(super) mod thread_private;

use super::Translator;
pub(super) use super::shared_state::{Access, Shared};
use crate::constants::gfx10::FIELD_SHARED;
use crate::constants::{BYTE_TO_DWORD_SHIFT, DRAW_SHARED_DWORDS};
use crate::model::{
    BinaryOp, Error, Generation, Instruction, Operation, ShaderBinary, ShaderStage, SharedOp,
    ValueId, ValueKind,
};

/// Whether `binary` is a gfx7 draw, whose data share is one `Private` array per invocation (a
/// fragment shader has no `Workgroup` storage).
pub(super) fn draw(binary: &ShaderBinary) -> bool {
    binary.generation == Generation::Gfx7
        && binary.stage == ShaderStage::Pixel
        && binary.registers.dispatch.is_none()
}

impl Translator<'_> {
    fn refuse_shared(&self, instruction: &Instruction, reason: &str) -> Error {
        self.error(instruction, FIELD_SHARED, reason)
    }

    /// Puts a barrier in, when the lockstep rule needs one before this access.
    pub(super) fn before_shared(
        &mut self,
        instruction: &Instruction,
        access: Access,
    ) -> Result<(), Error> {
        if self.shared_dwords() == 0 && !self.draw_shared() {
            let reason = "the group has no shared memory (LDS_SIZE 0), so this has no rule";
            return Err(self.refuse_shared(instruction, reason));
        }
        if self.draw_shared() && self.shared.draw_first.is_none() {
            self.shared.draw_first = Some(instruction.offset);
        }
        if self.shared.needs_barrier(access) {
            let group = !self.shared.thread_private();
            self.barrier(instruction, group)?;
        }
        self.shared.note(access);
        Ok(())
    }

    /// `s_barrier`.
    pub(super) fn group_barrier(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (values, effects) = (self.program.values.len(), self.program.block.len());
        let in_loop = !self.frames.is_empty();
        self.shared
            .open(instruction.offset, values, effects, in_loop);
        self.barrier(instruction, true)
    }

    fn barrier(&mut self, instruction: &Instruction, group: bool) -> Result<(), Error> {
        let ends_inside = self.binary.registers.dispatch;
        if group && ends_inside.is_some_and(|entry| entry.ends_inside_group) {
            let reason = "a group barrier in a dispatch that may end inside a group has no rule";
            return Err(self.refuse_shared(instruction, reason));
        }
        let after = u32::try_from(self.program.values.len())
            .map_err(|_| Error::InvalidIr("value arena exceeds u32 indices".into()))?;
        self.program.block.push(Operation::Barrier { after, group });
        self.new_stretch();
        self.shared.restore((false, None));
        if group {
            let reason = "a group barrier in a loop that may turn more often in some threads";
            self.frames
                .iter_mut()
                .for_each(|frame| frame.together = Some(reason));
        }
        Ok(())
    }

    /// The group's dwords of shared memory.
    pub(super) fn shared_dwords(&self) -> u32 {
        let entry = self.binary.registers.dispatch;
        entry.map_or(0, |entry| entry.shared_dwords)
    }

    /// Whether this program is a gfx7 draw, whose data share is one `Private` array per
    /// invocation (a fragment shader has no `Workgroup` storage): every access must be the
    /// invocation's own, checked once the program is translated (`check_draw_shared`).
    pub(super) fn draw_shared(&self) -> bool {
        draw(self.binary)
    }

    /// A draw's data share: every access must be the invocation's own, and the array is as
    /// large as those addresses can reach. A program whose access may be another
    /// invocation's (or reaches past `DRAW_SHARED_DWORDS`) is refused by name.
    pub(super) fn check_draw_shared(&mut self) -> Result<(), Error> {
        if !self.draw_shared() {
            return Ok(());
        }
        let mut dwords = Vec::new();
        for operation in &self.program.block {
            if let Operation::Shared { dword, .. } = operation {
                dwords.push(*dword);
            }
        }
        for value in &self.program.values {
            if let ValueKind::SharedWord { dword } = value.kind {
                dwords.push(dword);
            }
        }
        if dwords.is_empty() {
            return Ok(());
        }
        let length = draw_shared::draw_array(&self.program, &dwords);
        let Some(length) = length.filter(|it| *it <= DRAW_SHARED_DWORDS) else {
            let offset = self.shared.draw_first.unwrap_or(0);
            let reason = format!(
                "the LDS access may be another invocation's, or reaches past \
                 {DRAW_SHARED_DWORDS} dwords; a draw's data share is a private array"
            );
            return Err(Error::decode(
                self.binary.generation,
                offset,
                FIELD_SHARED,
                reason,
            ));
        };
        self.program.draw_shared = Some(length);
        Ok(())
    }

    /// The dword a byte address falls in.
    pub(super) fn shared_dword(&mut self, bytes: ValueId) -> Result<ValueId, Error> {
        self.with(BinaryOp::ShiftRightLogical, bytes, BYTE_TO_DWORD_SHIFT)
    }

    pub(super) fn shared_load(&mut self, dword: ValueId) -> Result<ValueId, Error> {
        self.word(ValueKind::SharedWord { dword })
    }

    /// Stores or updates a dword under the lane's predicate. An update the program reads
    /// gives the word it found. With `gds` it is the Global Data Share, the console's own
    /// memory kept on the device (`backend/spirv/gds.rs`).
    pub(super) fn shared_update(
        &mut self,
        instruction: &Instruction,
        op: SharedOp,
        dword: ValueId,
        value: ValueId,
        returns: bool,
        gds: bool,
    ) -> Result<Option<ValueId>, Error> {
        self.check_effect(instruction)?;
        let lane = self.lane()?;
        let guard = (self.known(lane) != Some(true)).then_some(lane);
        let result = match returns {
            true => Some(self.word(ValueKind::UpdateResult)?),
            false => None,
        };
        self.program.block.push(Operation::Shared {
            op,
            dword,
            value,
            guard,
            result,
            gds,
        });
        Ok(result)
    }
}
