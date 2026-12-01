//! Operations that read another lane. The translator follows one lane, so these have a rule
//! only where every lane that could be read holds the same value.

use std::collections::HashSet;

use crate::constants::FIELD_REGISTER;
use crate::model::{Error, Input, Instruction, ValueId, ValueKind};
use crate::translate::Translator;

impl Translator<'_> {
    /// Whether a value is the same in every lane of a wave: it is made only of constants,
    /// the dispatch's words, the group's numbers, and memory read at such an address. What
    /// decides a select counts too, so a value kept from before a masked write isn't.
    ///
    /// A wave loads a constant once, and each thread here loads it itself. They differ only
    /// if the dispatch writes its own constants, which other waves could then see as well.
    fn same_in_every_lane(&self, value: ValueId) -> Result<bool, Error> {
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
                | ValueKind::Buffer { .. }
                | ValueKind::Input(Input::GroupId(_)) => {}
                ValueKind::Unary { .. }
                | ValueKind::Binary { .. }
                | ValueKind::Ternary { .. }
                | ValueKind::Compare { .. }
                | ValueKind::Logic { .. }
                | ValueKind::LogicNot { .. }
                | ValueKind::Select { .. }
                | ValueKind::BufferWord { .. } => open.extend(kind.operands()),
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// `v_readfirstlane_b32` of a value that is the same in every lane is that value.
    pub(super) fn first_lane(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let value = self.read(instruction, instruction.sources[0])?;
        if !self.same_in_every_lane(value)? {
            let reason = "the value may differ between lanes, and one lane is followed";
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        self.write(instruction, instruction.destination, value)
    }
}
