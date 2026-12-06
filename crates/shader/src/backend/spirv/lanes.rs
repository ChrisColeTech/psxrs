//! Reads of another invocation's value: `OpGroupNonUniformShuffle` within the subgroup. The
//! translator only makes them where every invocation of the subgroup computes them together
//! (`translate/dpp.rs`): values are emitted outside any branch, and a loop holding one turns
//! as often in every thread of the group.

use rspirv::dr::Operand;
use rspirv::spirv::{Capability, Op, Scope};

use super::Emitter;
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    /// Declares a capability once.
    pub(super) fn capability_once(&mut self, capability: Capability) {
        let declared = |instruction: &rspirv::dr::Instruction| {
            instruction.operands.first() == Some(&Operand::Capability(capability))
        };
        if !self.builder.module_ref().capabilities.iter().any(declared) {
            self.builder.capability(capability);
        }
    }

    /// Emits value `index`: `value` in subgroup invocation `lane`.
    pub(super) fn shuffle(
        &mut self,
        index: usize,
        value: ValueId,
        lane: ValueId,
    ) -> Result<(), Error> {
        self.capability_once(Capability::GroupNonUniform);
        self.capability_once(Capability::GroupNonUniformShuffle);
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, Scope::Subgroup as u32);
        let operands = [scope, self.id(value)?, self.id(lane)?];
        let id = self.instruction(Op::GroupNonUniformShuffle, word, &operands)?;
        self.ids[index] = Some(id);
        Ok(())
    }

    /// Emits value `index`: the first subgroup invocation whose `on` holds, by
    /// `OpGroupNonUniformBallot` and `OpGroupNonUniformBallotFindLSB`; 0 when none does
    /// (the search answers -1 then, and an invocation number is below 128).
    pub(super) fn first_on(&mut self, index: usize, on: ValueId) -> Result<(), Error> {
        self.capability_once(Capability::GroupNonUniform);
        self.capability_once(Capability::GroupNonUniformBallot);
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, Scope::Subgroup as u32);
        let ballot_type = self.builder.type_vector(word, 4);
        let operands = [scope, self.id(on)?];
        let ballot = self.instruction(Op::GroupNonUniformBallot, ballot_type, &operands)?;
        let operands = [scope, ballot];
        let first = self.instruction(Op::GroupNonUniformBallotFindLSB, word, &operands)?;
        let (limit, zero) = (
            self.builder.constant_bit32(word, 128),
            self.builder.constant_bit32(word, 0),
        );
        let boolean = self.builder.type_bool();
        let some = self.instruction(Op::ULessThan, boolean, &[first, limit])?;
        let id = self.instruction(Op::Select, word, &[some, first, zero])?;
        self.ids[index] = Some(id);
        Ok(())
    }
}
