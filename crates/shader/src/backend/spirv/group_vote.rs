//! A vote over a compute program's whole workgroup (`SubgroupOp::AnyInGroup`): each subgroup
//! votes (`OpGroupNonUniformAny`) and writes its answer to its word of a `Workgroup` array, the
//! group meets at a barrier, every invocation ORs every word, and the group meets again before
//! any subgroup can vote into the array a second time (in a loop's next turn). It is what lets
//! a loop that holds a cross-half exchange turn as often in every invocation
//! (`translate/shared_loops.rs`); the design is shadPS4's for wave64 on 32-wide subgroups,
//! where a wave-uniform value meets in shared memory (design read only,
//! `ir/passes/lower_wave64_pass.cpp`), and D1's (docs/waves/M7.md §12.1).
//!
//! Every invocation of the group reaches both barriers: the vote is emitted outside any
//! branch, and the loops around it turn together by this same vote.

use rspirv::dr::{Instruction, Operand};
use rspirv::spirv::{Op, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::constants::WAVE32_LANES;
use crate::model::Error;

impl Emitter<'_> {
    /// A variable at the module's level: the function is being built, where `OpVariable`
    /// would land in it.
    pub(in crate::backend::spirv) fn global_variable(
        &mut self,
        pointer: Word,
        class: StorageClass,
    ) -> Word {
        let id = self.builder.id();
        let operands = vec![Operand::StorageClass(class)];
        let variable = Instruction::new(Op::Variable, Some(pointer), Some(id), operands);
        self.builder.module_mut().types_global_values.push(variable);
        id
    }

    /// Whether any invocation of the workgroup has `half_vote`'s subgroup answer.
    pub(in crate::backend::spirv) fn group_vote(&mut self, half_vote: Word) -> Result<Word, Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let count = threads.div_ceil(WAVE32_LANES).max(1);
        let length = self.builder.constant_bit32(word, count);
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
        let answer = self.builder.select(word, None, half_vote, one, zero);
        let answer = answer.map_err(backend_error)?;
        let place = self.builder.access_chain(element, None, slots, [mine]);
        let place = place.map_err(backend_error)?;
        self.builder
            .store(place, answer, None, [])
            .map_err(backend_error)?;
        self.group_barrier(true)?;
        let mut any = zero;
        for index in 0..count {
            let at = self.builder.constant_bit32(word, index);
            let there = self.builder.access_chain(element, None, slots, [at]);
            let there = there.map_err(backend_error)?;
            let theirs = self.builder.load(word, None, there, None, []);
            let theirs = theirs.map_err(backend_error)?;
            let joined = self.builder.bitwise_or(word, None, any, theirs);
            any = joined.map_err(backend_error)?;
        }
        self.group_barrier(true)?;
        self.builder
            .i_not_equal(boolean, None, any, zero)
            .map_err(backend_error)
    }
}
