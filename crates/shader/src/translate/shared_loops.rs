//! Which programs' shared memory may be each lane's own, and which loops may hold a group
//! barrier (`shared.rs`).

use std::collections::HashSet;

use super::Translator;
use crate::constants::gfx10::FIELD_SHARED;
use crate::constants::gfx10_opcodes::{OPERATIONS, ds};
use crate::model::{Class, Error, Input, Instruction, ShaderBinary, ValueId, ValueKind};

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
    /// Whether a value is the same in every thread of the group: made of constants, the
    /// dispatch's words, the group's numbers and loop variables whose first and next values
    /// are (a variable is taken to be while its own next value is checked).
    fn same_in_group(&self, value: ValueId) -> Result<bool, Error> {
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
                | ValueKind::Input(Input::GroupId(_)) => {}
                ValueKind::Carried => {
                    let carries = self.program.loops.iter().flat_map(|found| &found.carried);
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
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// A loop with a group barrier must turn as often in every thread of the group.
    pub(super) fn check_loop_barrier(
        &self,
        header: &Instruction,
        again: ValueId,
    ) -> Result<(), Error> {
        if self.same_in_group(again)? {
            return Ok(());
        }
        let reason = "a group barrier in a loop that may turn more often in some threads";
        Err(self.error(header, FIELD_SHARED, reason))
    }
}
