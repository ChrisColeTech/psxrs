//! A vote over a wave of 64 of a compute program, which the device runs as two subgroups of 32
//! (`translate/kept_words/vcc_branches.rs`): each half votes (`OpGroupNonUniformAny`), writes
//! its answer to its subgroup's word of a `Workgroup` array, the group meets at a barrier, each
//! half reads the other's word, and the group meets again before any half can vote into the
//! array a second time (in a loop's next turn). Subgroups `2k` and `2k + 1` are the wave's two
//! halves: the group is whole waves and a subgroup is 32 consecutive threads (`dpp.rs`).
//!
//! Every invocation of the group must reach both barriers: the values are emitted outside any
//! branch, the translator makes a loop around the vote turn as often in every thread of the
//! group, and refuses the vote where the dispatch may end inside a group.

#[path = "group_vote.rs"]
mod group_vote;

use rspirv::dr::{Instruction, Operand};
use rspirv::spirv::{BuiltIn, Decoration, Op, Scope, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::constants::WAVE32_LANES;
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    /// `SubgroupId`, declared once.
    pub(super) fn subgroup_id(&mut self) -> Word {
        let found = self.builder.module_ref().annotations.iter().find_map(|it| {
            let decorated = it.class.opcode == Op::Decorate
                && it.operands.get(2) == Some(&Operand::BuiltIn(BuiltIn::SubgroupId));
            match (decorated, it.operands.first()) {
                (true, Some(Operand::IdRef(id))) => Some(*id),
                _ => None,
            }
        });
        if let Some(found) = found {
            return found;
        }
        let word = self.types.word;
        let pointer = self.builder.type_pointer(None, StorageClass::Input, word);
        let variable = self.global_variable(pointer, StorageClass::Input);
        let built_in = [Operand::BuiltIn(BuiltIn::SubgroupId)];
        self.builder
            .decorate(variable, Decoration::BuiltIn, built_in);
        self.interface.push(variable);
        variable
    }

    /// A variable at the module's level: the function is being built, where `OpVariable`
    /// would land in it.
    pub(super) fn global_variable(&mut self, pointer: Word, class: StorageClass) -> Word {
        let id = self.builder.id();
        let operands = vec![Operand::StorageClass(class)];
        let variable = Instruction::new(Op::Variable, Some(pointer), Some(id), operands);
        self.builder.module_mut().types_global_values.push(variable);
        id
    }

    /// `value` as lane `lane` of this invocation's wave has it (`v_readlane_b32`): in a wave of
    /// 32 the subgroup's invocation `lane` (`OpGroupNonUniformBroadcast`); in a wave of 64 each
    /// half broadcasts its invocation `lane % 32`, writes it to its subgroup's word of a
    /// `Workgroup` array, and after a barrier the half that has `lane` is read, as
    /// `wave_vote` does (the same conditions: whole waves, outside loops). In a loop
    /// (`looped`) it is the subgroup's invocation `lane % 32` (`wave_first.rs`'s doc).
    pub(super) fn wave_lane(
        &mut self,
        value: ValueId,
        lane: u32,
        looped: bool,
    ) -> Result<Word, Error> {
        let word = self.types.word;
        let scope = self.builder.constant_bit32(word, Scope::Subgroup as u32);
        let place = self.builder.constant_bit32(word, lane % WAVE32_LANES);
        let own = self.id(value)?;
        let mine = self
            .builder
            .group_non_uniform_broadcast(word, None, scope, own, place)
            .map_err(backend_error)?;
        if self.binary.registers.wave_size == WAVE32_LANES || looped {
            return Ok(mine);
        }
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let length = self.builder.constant_bit32(word, threads / WAVE32_LANES);
        let array = self.builder.type_array(word, length);
        let pointer = self
            .builder
            .type_pointer(None, StorageClass::Workgroup, array);
        let slots = self.global_variable(pointer, StorageClass::Workgroup);
        let element = self
            .builder
            .type_pointer(None, StorageClass::Workgroup, word);
        let id_variable = self.subgroup_id();
        let id = self.builder.load(word, None, id_variable, None, []);
        let id = id.map_err(backend_error)?;
        let (all, half) = (
            self.builder.constant_bit32(word, !1),
            self.builder.constant_bit32(word, lane / WAVE32_LANES),
        );
        let first = self.builder.bitwise_and(word, None, id, all);
        let first = first.map_err(backend_error)?;
        let there = self.builder.bitwise_or(word, None, first, half);
        let there = there.map_err(backend_error)?;
        let slot = self.builder.access_chain(element, None, slots, [id]);
        let slot = slot.map_err(backend_error)?;
        self.builder
            .store(slot, mine, None, [])
            .map_err(backend_error)?;
        self.group_barrier()?;
        let from = self.builder.access_chain(element, None, slots, [there]);
        let from = from.map_err(backend_error)?;
        let found = self.builder.load(word, None, from, None, []);
        let found = found.map_err(backend_error)?;
        self.group_barrier()?;
        Ok(found)
    }

    /// `value` as the invocation at the same subgroup lane in the other half of this
    /// invocation's wave of 64 has it (`SubgroupOp::OtherHalf`): each invocation writes its
    /// word to its slot of a `Workgroup` array (subgroup `s`, lane `l`: `32 s + l`), the group
    /// meets at a barrier, each reads slot `32 (s ^ 1) + l`, and the group meets again.
    pub(super) fn other_half(&mut self, value: ValueId) -> Result<Word, Error> {
        let word = self.types.word;
        let Some(lane_variable) = self.subgroup_lane else {
            return Err(Error::Spirv(
                "the other half's word, with no subgroup lane".into(),
            ));
        };
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let length = self.builder.constant_bit32(word, threads);
        let array = self.builder.type_array(word, length);
        let pointer = (self.builder).type_pointer(None, StorageClass::Workgroup, array);
        let slots = self.global_variable(pointer, StorageClass::Workgroup);
        let element = (self.builder).type_pointer(None, StorageClass::Workgroup, word);
        let (one, shift) = (
            self.builder.constant_bit32(word, 1),
            self.builder
                .constant_bit32(word, WAVE32_LANES.trailing_zeros()),
        );
        let lane = self.builder.load(word, None, lane_variable, None, []);
        let lane = lane.map_err(backend_error)?;
        let id_variable = self.subgroup_id();
        let id = self.builder.load(word, None, id_variable, None, []);
        let id = id.map_err(backend_error)?;
        let other = self.builder.bitwise_xor(word, None, id, one);
        let other = other.map_err(backend_error)?;
        let slot = |builder: &mut rspirv::dr::Builder, subgroup: Word| {
            let first = builder.shift_left_logical(word, None, subgroup, shift)?;
            let index = builder.bitwise_or(word, None, first, lane)?;
            builder.access_chain(element, None, slots, [index])
        };
        let (mine, theirs) = (
            slot(&mut self.builder, id).map_err(backend_error)?,
            slot(&mut self.builder, other).map_err(backend_error)?,
        );
        let own = self.id(value)?;
        self.builder
            .store(mine, own, None, [])
            .map_err(backend_error)?;
        self.group_barrier()?;
        let found = self.builder.load(word, None, theirs, None, []);
        let found = found.map_err(backend_error)?;
        self.group_barrier()?;
        Ok(found)
    }

    /// Whether any invocation of this invocation's wave of 64 has `half_vote`'s subgroup
    /// answer: `half_vote` (a lane bit, this subgroup's `Any`) or the other half's.
    pub(super) fn wave_vote(&mut self, half_vote: Word) -> Result<Word, Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let length = self.builder.constant_bit32(word, threads / WAVE32_LANES);
        let array = self.builder.type_array(word, length);
        let pointer = self
            .builder
            .type_pointer(None, StorageClass::Workgroup, array);
        let slots = self.global_variable(pointer, StorageClass::Workgroup);
        let element = self
            .builder
            .type_pointer(None, StorageClass::Workgroup, word);
        let (one, zero) = (
            self.builder.constant_bit32(word, 1),
            self.builder.constant_bit32(word, 0),
        );
        let id_variable = self.subgroup_id();
        let mine = self.builder.load(word, None, id_variable, None, []);
        let mine = mine.map_err(backend_error)?;
        let other = self.builder.bitwise_xor(word, None, mine, one);
        let other = other.map_err(backend_error)?;
        let answer = self.builder.select(word, None, half_vote, one, zero);
        let answer = answer.map_err(backend_error)?;
        let place = self.builder.access_chain(element, None, slots, [mine]);
        let place = place.map_err(backend_error)?;
        self.builder
            .store(place, answer, None, [])
            .map_err(backend_error)?;
        self.group_barrier()?;
        let there = self.builder.access_chain(element, None, slots, [other]);
        let there = there.map_err(backend_error)?;
        let theirs = self.builder.load(word, None, there, None, []);
        let theirs = theirs.map_err(backend_error)?;
        self.group_barrier()?;
        let set = self.builder.i_not_equal(boolean, None, theirs, zero);
        let set = set.map_err(backend_error)?;
        self.builder
            .logical_or(boolean, None, half_vote, set)
            .map_err(backend_error)
    }
}
