//! Which programs' shared memory may be each lane's own, and which loops may hold a group
//! barrier (`shared.rs`).

use std::collections::HashSet;

use super::Translator;
use crate::constants::gfx10::FIELD_SHARED;
use crate::constants::gfx10_opcodes::{OPERATIONS, ds};
use crate::model::{
    Carry, Class, Error, Generation, Input, Instruction, ShaderBinary, ShaderStage, SubgroupOp,
    ValueId, ValueKind, ValueType,
};

/// The group is one wave and every data-share access is `ds_*_addtid_b32`.
pub(super) fn lane_private(binary: &ShaderBinary, instructions: &[Instruction]) -> bool {
    let threads: u32 = binary.registers.workgroup_size.iter().product();
    let addtid = |instruction: &Instruction| {
        let row = OPERATIONS.get(usize::from(instruction.opcode));
        match row {
            Some(row) if instruction.class == Class::Gfx10 && row.class == "ds" => {
                [ds::DS_READ_ADDTID_B32, ds::DS_WRITE_ADDTID_B32].contains(&row.number)
            }
            _ => true,
        }
    };
    threads <= binary.registers.wave_size && instructions.iter().all(addtid)
}

impl Translator<'_> {
    /// Whether this is a gfx7 compute program: its loops diverge per invocation, as shadPS4's
    /// do, and turn together only around a group barrier (docs/waves/L1-GFX7.md §5).
    pub(super) fn gfx7_dispatch(&self) -> bool {
        self.binary.stage == ShaderStage::Compute && self.binary.generation == Generation::Gfx7
    }

    /// Whether a value is the same in every thread of the group: made of constants, the
    /// dispatch's words, the group's numbers and loop variables whose first and next values
    /// are (a variable is taken to be while its own next value is checked).
    pub(super) fn same_in_group(
        &self,
        value: ValueId,
        open_carries: &[Carry],
    ) -> Result<bool, Error> {
        let mut open = vec![value];
        let mut seen = HashSet::new();
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            let kind = &self.program.value(id)?.kind;
            match kind {
                ValueKind::Constant(_)
                | ValueKind::Flag(_)
                | ValueKind::UserData(_)
                | ValueKind::TableWord(_)
                | ValueKind::Input(Input::GroupId(_))
                | ValueKind::Subgroup(SubgroupOp::AnyInGroup, _)
                | ValueKind::Buffer { .. }
                | ValueKind::BuiltBuffer { .. }
                | ValueKind::Image { .. }
                | ValueKind::BuiltImage { .. }
                | ValueKind::Sampler { .. }
                | ValueKind::BuiltSampler { .. }
                | ValueKind::FetchedBuffer { .. }
                | ValueKind::FetchedWord { .. } => {}
                // A vote is one value across its whole scope: `Any` across a compute wave of 32.
                // A scalar branch on VCC takes its way by it (`kept_words/vcc_branches.rs`), so
                // a loop around such a branch turns as often in every thread of the wave. A
                // wave of 64's vote (`AnyInWave`) is its subgroup's inside a loop
                // (`backend/spirv/wave_vote.rs`), so it is not counted.
                ValueKind::Subgroup(SubgroupOp::Any, _) if !self.gfx7_dispatch() => {}
                ValueKind::Carried => {
                    let carries = self.program.loops.iter().flat_map(|found| &found.carried);
                    let carries = carries.chain(open_carries);
                    let Some(carry) = carries.into_iter().find(|carry| carry.variable == id) else {
                        return Ok(false);
                    };
                    open.extend([carry.initial, carry.next]);
                }
                ValueKind::Unary { .. }
                | ValueKind::Binary { .. }
                | ValueKind::Ternary { .. }
                | ValueKind::Compare { .. }
                | ValueKind::Logic { .. }
                | ValueKind::LogicNot { .. }
                | ValueKind::Select { .. } => open.extend(kind.operands()),
                // A word the scalar unit loaded (`s_buffer_load_dword` into an SGPR, its table
                // word, and words behind a pointer) is the same in every thread when the
                // program writes no memory (`unwritten_memory.rs`, as `same_in_every_lane` has).
                kind if let Some(place) = self.memory_place(kind) => open.extend(place),
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// The loop condition that every thread of the group turns together: any thread's `again`.
    /// A thread whose own `again` is false goes on turning with its predicate off.
    pub(super) fn group_again(&mut self, again: ValueId) -> Result<ValueId, Error> {
        self.bit(ValueKind::Subgroup(SubgroupOp::AnyInGroup, again))
    }

    /// A loop with a group barrier, or a read of another lane, must turn as often in every
    /// thread of the group. One whose condition may differ between threads is made to: in a
    /// gfx7 compute program it goes round again while any invocation of the group does
    /// (`SubgroupOp::AnyInGroup`, docs/waves/W2c.md §2). An invocation that has left keeps
    /// its predicate false for the turns it would not have run, so it writes nothing and its
    /// registers keep their values, as a lane whose EXEC bit is clear does on GCN while its
    /// wave goes on; the lane's own predicate stays the loop variable's next value. Anywhere
    /// else the loop is refused.
    pub(super) fn check_loop_together(
        &mut self,
        header: &Instruction,
        again: ValueId,
        reason: &'static str,
    ) -> Result<(), Error> {
        if self.same_in_group(again, &[])? {
            return Ok(());
        }
        // gfx7's waves of 64 only (docs/waves/W2c.md §2): gfx10's keep their refusal.
        let compute =
            self.binary.stage == ShaderStage::Compute && self.binary.generation == Generation::Gfx7;
        let ends = self.program.values.len();
        let last = self.program.loops.last();
        // The loop just recorded, with no value made after it (`close` made none).
        let recorded = last.filter(|it| it.again == again && it.values.end as usize == ends);
        if !compute || recorded.is_none() {
            return Err(self.error(header, FIELD_SHARED, reason));
        }
        let kind = ValueKind::Subgroup(SubgroupOp::AnyInGroup, again);
        let group = self.program.add_value(ValueType::Bool, kind)?;
        if let Some(found) = self.program.loops.last_mut() {
            found.again = group;
            found.values.end += 1;
        }
        Ok(())
    }
}
