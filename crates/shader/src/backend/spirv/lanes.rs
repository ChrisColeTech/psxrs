//! Reads of another invocation's value: `OpGroupNonUniformShuffle` within the subgroup. The
//! translator only makes them where every invocation of the subgroup computes them together
//! (`translate/dpp.rs`): values are emitted outside any branch, and a loop holding one turns
//! as often in every thread of the group.

use rspirv::dr::{Instruction, Operand};
use rspirv::spirv::{Capability, GroupOperation, Op, Scope, Word};

use super::{Emitter, backend_error};
use crate::constants::GRAPHICS_VOTE;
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
        let vote = op.is_vote();
        self.capability_once(match (vote, op) {
            (_, SubgroupOp::Lane(_)) => Capability::GroupNonUniformBallot,
            (true, _) => Capability::GroupNonUniformVote,
            (false, _) => Capability::GroupNonUniformArithmetic,
        });
        if let SubgroupOp::Lane(lane) = op {
            let looped = self.looped(index);
            let id = self.wave_lane(value, u32::from(lane), looped)?;
            self.ids[index] = Some(id);
            return Ok(());
        }
        if op == SubgroupOp::OtherHalf {
            self.ids[index] = Some(self.other_half(value)?);
            return Ok(());
        }
        let graphics = matches!(self.binary.stage, ShaderStage::Pixel | ShaderStage::Vertex);
        if vote && graphics {
            self.graphics_vote()?;
        }
        let (word, boolean) = (self.types.word, self.boolean());
        let scope = self.builder.constant_bit32(word, Scope::Subgroup as u32);
        let value = self.id(value)?;
        let reduce = GroupOperation::Reduce;
        let builder = &mut self.builder;
        let id = match op {
            SubgroupOp::Any | SubgroupOp::AnyInWave | SubgroupOp::AnyInGroup => {
                builder.group_non_uniform_any(boolean, None, scope, value)
            }
            SubgroupOp::Or => {
                builder.group_non_uniform_bitwise_or(word, None, scope, reduce, value, None)
            }
            SubgroupOp::UnsignedMaximum => {
                builder.group_non_uniform_u_max(word, None, scope, reduce, value, None)
            }
            SubgroupOp::Lane(_) | SubgroupOp::OtherHalf => {
                return Err(Error::Spirv("a lane read is emitted first".into()));
            }
        };
        let mut id = id.map_err(backend_error)?;
        match op {
            // In a loop, the subgroup's own vote (`wave_first.rs`'s doc).
            SubgroupOp::AnyInWave if self.looped(index) => {}
            SubgroupOp::AnyInWave => id = self.wave_vote(id)?,
            SubgroupOp::AnyInGroup => id = self.group_vote(id)?,
            _ => {}
        }
        self.ids[index] = Some(id);
        Ok(())
    }

    /// A vote in a pixel or vertex program takes the device's subgroup for the wave: which
    /// lanes share a wave is the hardware's choice, and a subgroup is a wave the console could
    /// have filled (its other lanes empty). A program that reads other lanes depends on that
    /// choice, so it is refused by name.
    fn graphics_vote(&self) -> Result<(), Error> {
        let values = &self.program.values;
        let kind = |id: ValueId| values.get(id.0 as usize).map(|it| &it.kind);
        // The scalars a loop leaves come from the invocation that turned the most
        // (`translate/kept_words/wave_follow.rs`): the subgroup taken for the wave, not a read.
        let most = |id: ValueId| {
            matches!(
                kind(id),
                Some(ValueKind::Subgroup(SubgroupOp::UnsignedMaximum, _))
            )
        };
        let last_turn = |id: ValueId| match kind(id) {
            Some(ValueKind::FirstOn(on)) => match kind(*on) {
                Some(ValueKind::Compare { left, right, .. }) => most(*left) || most(*right),
                _ => false,
            },
            _ => false,
        };
        let reads = |value: &crate::model::Value| match value.kind {
            ValueKind::Shuffle { lane, .. } => !last_turn(lane),
            ValueKind::FirstOn(on) => {
                !matches!(kind(on), Some(ValueKind::Compare { left, right, .. }) if most(*left) || most(*right))
            }
            ValueKind::Subgroup(op, _) => op == SubgroupOp::Or,
            _ => false,
        };
        match self.program.values.iter().any(reads) {
            true => Err(Error::Spirv(GRAPHICS_VOTE.into())),
            false => Ok(()),
        }
    }

    /// `MaximallyReconvergesKHR` (SPV_KHR_maximal_reconvergence) on the entry point of a
    /// module with a subgroup OR, or a compute module that reads the first lane on
    /// (`translate/gfx10/lanes.rs`): the device turns it on with
    /// `VK_KHR_shader_maximal_reconvergence` (`gpu` refuses the module without it).
    pub(super) fn reconverge(&mut self, function: Word) {
        let (program, compute) = (self.program, self.binary.stage == ShaderStage::Compute);
        let needs = |value: &crate::model::Value| match value.kind {
            ValueKind::Subgroup(..) => true,
            ValueKind::FirstOn(_) | ValueKind::FirstLaneWave(..) | ValueKind::WaveMask { .. } => {
                compute
            }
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
