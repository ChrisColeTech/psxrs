//! `v_readfirstlane_b32` on a gfx7 wave of 64: the value of the first on invocation of the
//! wave, which the device runs as two subgroups of 32. Each subgroup finds its first on
//! invocation and takes its value, writes it and whether it found one to its words of two
//! `Workgroup` arrays, the group meets at a barrier, each half reads both, the low half's
//! answer wins, and the group meets again before a second use (`backend/spirv/wave_vote.rs`
//! has the machinery and the conditions).

use rspirv::spirv::{Capability, Op, Scope, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::constants::WAVE32_LANES;
use crate::model::{Error, ValueId};

impl Emitter<'_> {
    pub(super) fn first_lane_wave(&mut self, value: ValueId, on: ValueId) -> Result<Word, Error> {
        let word = self.types.word;
        let (boolean, on) = (self.boolean(), self.id(on)?);
        let scope = self.builder.constant_bit32(word, Scope::Subgroup as u32);
        self.capability_once(Capability::GroupNonUniform);
        self.capability_once(Capability::GroupNonUniformBallot);
        self.capability_once(Capability::GroupNonUniformShuffle);
        self.capability_once(Capability::GroupNonUniformVote);
        let ballot_type = self.builder.type_vector(word, 4);
        let ballot = self.instruction(Op::GroupNonUniformBallot, ballot_type, &[scope, on])?;
        let first = self.instruction(Op::GroupNonUniformBallotFindLSB, word, &[scope, ballot])?;
        let any = self
            .builder
            .group_non_uniform_any(boolean, None, scope, on)
            .map_err(backend_error)?;
        let mine = self.instruction(
            Op::GroupNonUniformShuffle,
            word,
            &[scope, self.id(value)?, first],
        )?;
        let zero = self.builder.constant_bit32(word, 0);
        let one = self.builder.constant_bit32(word, 1);
        let any_word = self.instruction(Op::Select, word, &[any, one, zero])?;
        let mine_word = self.instruction(Op::Select, word, &[any, mine, zero])?;
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let length = self.builder.constant_bit32(word, threads / WAVE32_LANES);
        let array = self.builder.type_array(word, length);
        let pointer = self
            .builder
            .type_pointer(None, StorageClass::Workgroup, array);
        let any_slots = self.global_variable(pointer, StorageClass::Workgroup);
        let value_slots = self.global_variable(pointer, StorageClass::Workgroup);
        let element = self
            .builder
            .type_pointer(None, StorageClass::Workgroup, word);
        let id_variable = self.subgroup_id();
        let id = self.builder.load(word, None, id_variable, None, []);
        let id = id.map_err(backend_error)?;
        for (slots, stored) in [(any_slots, any_word), (value_slots, mine_word)] {
            let place = self.builder.access_chain(element, None, slots, [id]);
            let place = place.map_err(backend_error)?;
            self.builder
                .store(place, stored, None, [])
                .map_err(backend_error)?;
        }
        self.group_barrier()?;
        // The wave is subgroups `2k` and `2k + 1`; the low half's answer wins.
        let all = self.builder.constant_bit32(word, !1);
        let low = self.builder.bitwise_and(word, None, id, all);
        let low = low.map_err(backend_error)?;
        let high = self.builder.bitwise_or(word, None, low, one);
        let high = high.map_err(backend_error)?;
        let load = |this: &mut Self, slots, at| -> Result<Word, Error> {
            let place = this.builder.access_chain(element, None, slots, [at]);
            let place = place.map_err(backend_error)?;
            this.builder
                .load(word, None, place, None, [])
                .map_err(backend_error)
        };
        let low_any = load(self, any_slots, low)?;
        let high_any = load(self, any_slots, high)?;
        let low_mine = load(self, value_slots, low)?;
        let high_mine = load(self, value_slots, high)?;
        let low_set = self.builder.i_not_equal(boolean, None, low_any, zero);
        let low_set = low_set.map_err(backend_error)?;
        let high_set = self.builder.i_not_equal(boolean, None, high_any, zero);
        let high_set = high_set.map_err(backend_error)?;
        let fallback = self.builder.select(word, None, high_set, high_mine, zero);
        let fallback = fallback.map_err(backend_error)?;
        let result = self.builder.select(word, None, low_set, low_mine, fallback);
        let result = result.map_err(backend_error)?;
        self.group_barrier()?;
        Ok(result)
    }
}
