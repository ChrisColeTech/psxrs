//! Stores in a dispatch land in the device's order, one lane at a time, as shadPS4's do: two
//! lanes of one wave storing the same bytes leave whichever the device ordered last
//! (reference-matched, shadPS4 `frontend/translate/vector_memory.cpp` buffer stores and
//! `data_share.cpp:228-270` LDS stores, each lane's own `OpStore`; docs/waves/L1-GFX7.md §5).
//! The console's rule (D2: the last active lane in lane order wins) is the wave model's
//! (`wave/emit/order.rs`), the fallback.

use super::Translator;
use crate::model::{Error, Instruction, Operation, SharedOp, ValueId};

impl Translator<'_> {
    /// Emits a store through `store`, given the lane's guard.
    pub(in crate::translate) fn lane_store(
        &mut self,
        mut store: impl FnMut(&mut Self, ValueId) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let on = self.lane()?;
        store(self, on)
    }

    /// An LDS store of `value` at `dword`, under the lane's guard.
    pub(in crate::translate) fn shared_store(
        &mut self,
        instruction: &Instruction,
        dword: ValueId,
        value: ValueId,
    ) -> Result<(), Error> {
        self.check_effect(instruction)?;
        self.lane_store(|this, lane| {
            let guard = (this.known(lane) != Some(true)).then_some(lane);
            this.program.block.push(Operation::Shared {
                op: SharedOp::Store,
                dword,
                value,
                compare: None,
                guard,
                result: None,
                gds: false,
            });
            Ok(())
        })
    }
}
