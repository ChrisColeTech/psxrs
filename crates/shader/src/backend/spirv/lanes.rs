//! Reads of another invocation's value: `OpGroupNonUniformShuffle` within the subgroup. The
//! translator only makes them where every invocation of the subgroup computes them together
//! (`translate/dpp.rs`): values are emitted outside any branch, and a loop holding one turns
//! as often in every thread of the group.

use rspirv::dr::{Instruction, Operand};
use rspirv::spirv::{Capability, GroupOperation, Op, Scope, Word};

use super::{Emitter, backend_error};
use crate::model::{Error, ShaderStage, SubgroupOp, ValueId, ValueKind};

const RECONVERGENCE_EXTENSION: &str = "SPV_KHR_maximal_reconvergence";
/// `ExecutionMode::MaximallyReconvergesKHR`, which this SPIR-V crate's version doesn't name.
const MAXIMALLY_RECONVERGES: u32 = 6023;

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

    /// Emits value `index`: `op` over the subgroup's invocations that run here
    /// (`OpGroupNonUniformBitwiseOr` or `UMax`, `Reduce`; `OpGroupNonUniformAny`). Only the
    /// invocations that compute it take part, so the module declares maximal reconvergence
    /// (`reconverge`): inside a loop that some invocations have left, those still in the same
    /// turn of it compute it together.
    pub(super) fn subgroup(
        &mut self,
        index: usize,
        op: SubgroupOp,
        value: ValueId,
    ) -> Result<(), Error> {
        self.capability_once(Capability::GroupNonUniform);
        self.capability_once(match op {
            SubgroupOp::Any => Capability::GroupNonUniformVote,
            _ => Capability::GroupNonUniformArithmetic,
        });
        let (word, boolean) = (self.types.word, self.boolean());
        let scope = self.builder.constant_bit32(word, Scope::Subgroup as u32);
        let value = self.id(value)?;
        let reduce = GroupOperation::Reduce;
        let builder = &mut self.builder;
        let id = match op {
            SubgroupOp::Any => builder.group_non_uniform_any(boolean, None, scope, value),
            SubgroupOp::Or => {
                builder.group_non_uniform_bitwise_or(word, None, scope, reduce, value, None)
            }
            SubgroupOp::UnsignedMaximum => {
                builder.group_non_uniform_u_max(word, None, scope, reduce, value, None)
            }
        };
        self.ids[index] = Some(id.map_err(backend_error)?);
        Ok(())
    }

    /// `MaximallyReconvergesKHR` (SPV_KHR_maximal_reconvergence) on the entry point of a
    /// module with a subgroup OR, or a compute module that reads the first lane on
    /// (`translate/gfx10/lanes.rs`): the device turns it on with
    /// `VK_KHR_shader_maximal_reconvergence` (`gpu` refuses the module without it).
    pub(super) fn reconverge(&mut self, function: Word) {
        let (program, compute) = (self.program, self.binary.stage == ShaderStage::Compute);
        let needs = |value: &crate::model::Value| match value.kind {
            ValueKind::Subgroup(..) => true,
            ValueKind::FirstOn(_) => compute,
            _ => false,
        };
        if !program.values.iter().any(needs) {
            return;
        }
        self.builder.extension(RECONVERGENCE_EXTENSION);
        let operands = vec![
            Operand::IdRef(function),
            Operand::LiteralBit32(MAXIMALLY_RECONVERGES),
        ];
        let mode = Instruction::new(Op::ExecutionMode, None, None, operands);
        self.builder.module_mut().execution_modes.push(mode);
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
