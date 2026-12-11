//! Stores and updates of the group's shared memory, or of the Global Data Share
//! (`shared.rs`).

use super::Translator;
use crate::model::{Error, Instruction, Operation, SharedOp, ValueId, ValueKind};

impl Translator<'_> {
    /// Stores or updates a dword under the lane's predicate. An update the program reads
    /// gives the word it found. With `gds` it is the Global Data Share, the console's own
    /// memory kept on the device (`backend/spirv/gds.rs`).
    pub(in crate::translate) fn shared_update(
        &mut self,
        instruction: &Instruction,
        op: SharedOp,
        dword: ValueId,
        value: ValueId,
        returns: bool,
        gds: bool,
    ) -> Result<Option<ValueId>, Error> {
        self.shared_update_with(instruction, op, (dword, value, None), (returns, gds))
    }

    /// As `shared_update`, with the comparand of a `CompareSwap`.
    pub(in crate::translate) fn shared_update_with(
        &mut self,
        instruction: &Instruction,
        op: SharedOp,
        (dword, value, compare): (ValueId, ValueId, Option<ValueId>),
        (returns, gds): (bool, bool),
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
            compare,
            guard,
            result,
            gds,
        });
        Ok(result)
    }
}
