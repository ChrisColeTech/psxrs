//! Scalars that follow the wave, in a wave of 32 of a compute program whose group is whole
//! subgroups: the wave is the device's subgroup, lane for invocation (`translate/dpp.rs`).
//!
//! **A scalar write is guarded by "the wave ran the block"**, `OpGroupNonUniformAny` of the
//! block's predicate, not by the lane's predicate: the scalar unit writes for the whole wave
//! whenever any lane runs the block. Every invocation computes the written value, from scalars
//! that are themselves the wave's, so a lane that was off holds what the wave holds. Words and
//! SCC follow the wave; lane masks stay the lane's bit (`masks.rs`).
//!
//! **After a loop**, an invocation that left early stopped writing while the wave went on.
//! Each invocation counts its own turns (a loop variable); a scalar loop variable is then the
//! one of the first invocation that turned as often as the subgroup's most (`UMax`, `FirstOn`,
//! a shuffle). Those still in the loop at its last turn hold the wave's scalars, by the guard
//! above. Every subgroup operation runs in a module that declares maximal reconvergence
//! (`backend/spirv/lanes.rs`): inside a loop, the invocations in the same turn run together.
//!
//! Anywhere else (waves of 64, other stages) a scalar the wave may hold otherwise is refused
//! (`wave_words.rs`).

use crate::constants::{COMPARE_NOT_EQUAL, WAVE32_LANES};
use crate::model::{
    BinaryOp, Domain, Error, Generation, Operand, ShaderStage, SubgroupOp, ValueId, ValueKind,
    ValueType,
};
use crate::translate::Translator;
use crate::translate::registers::Slot;

/// The compare outcome "equal".
const EQUAL: u8 = 0b010;

impl Translator<'_> {
    /// Whether scalars follow the wave here (the module's doc).
    pub(in crate::translate) fn follows_wave(&self) -> bool {
        let threads: u32 = self.binary.registers.workgroup_size.iter().product();
        let compute = self.binary.stage == ShaderStage::Compute
            && self.binary.registers.wave_size == WAVE32_LANES
            && threads.is_multiple_of(WAVE32_LANES);
        // A pixel or vertex program takes the subgroup for its wave (`vcc_branches.rs`).
        let graphics = matches!(self.binary.stage, ShaderStage::Pixel | ShaderStage::Vertex)
            && !self.binary.registers.lane_scalars;
        self.binary.generation == Generation::Gfx10 && (compute || graphics)
    }

    /// Whether a write of `value` to `operand` is a scalar that follows the wave.
    pub(in crate::translate) fn wave_scalar(
        &self,
        operand: Operand,
        value: ValueId,
    ) -> Result<bool, Error> {
        if !self.follows_wave() || matches!(operand, Operand::Vgpr(_) | Operand::Selected(_)) {
            return Ok(false);
        }
        let word = self.program.value(value)?.ty == ValueType::U32;
        Ok(operand == Operand::Scc || word)
    }

    /// The predicate a write of `value` to `operand` keeps the old value without: `guard`, or
    /// for a scalar that follows the wave, "any lane of the subgroup has `guard`".
    pub(in crate::translate) fn write_guard(
        &mut self,
        operand: Operand,
        value: ValueId,
        guard: ValueId,
    ) -> Result<ValueId, Error> {
        if self.known(guard).is_some() || !self.wave_scalar(operand, value)? {
            return Ok(guard);
        }
        // In a pixel or vertex program a block the whole wave takes or skips keeps the lane's
        // guard: the vote would say the same, and leaves a program that reads other lanes alone.
        let graphics = self.binary.stage != ShaderStage::Compute;
        if graphics && self.wave_uniform(guard)? {
            return Ok(guard);
        }
        self.bit(ValueKind::Subgroup(SubgroupOp::Any, guard))
    }

    /// Whether a lane bit is the same in every lane of the wave: made of SCC and VCC branch
    /// bits and votes (`kept_words`), and values `same_in_every_lane`.
    pub(in crate::translate) fn wave_uniform(&self, bit: ValueId) -> Result<bool, Error> {
        let mut open = vec![bit];
        while let Some(part) = open.pop() {
            let kept = &self.registers.kept;
            let taken = kept.scc_branches.contains(&part) || kept.wave.vcc_branches.contains(&part);
            match self.kind_of(part) {
                _ if taken => {}
                Some(ValueKind::Flag(_) | ValueKind::Subgroup(SubgroupOp::Any, _)) => {}
                Some(ValueKind::Subgroup(SubgroupOp::AnyInWave, _)) => {}
                Some(kind @ (ValueKind::Logic { .. } | ValueKind::LogicNot { .. })) => {
                    open.extend(kind.operands());
                }
                Some(kind @ ValueKind::Select { .. })
                    if self.program.value(part)?.ty == ValueType::Bool =>
                {
                    open.extend(kind.operands());
                }
                _ if self.same_in_every_lane(part, None)? => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// A loop's turn counter: its variable, and its first value `zero` (made before the loop).
    pub(in crate::translate) fn open_turns(
        &mut self,
        zero: ValueId,
    ) -> Result<(ValueId, ValueId), Error> {
        let variable = self.program.add_value(ValueType::U32, ValueKind::Carried)?;
        Ok((variable, zero))
    }

    /// The counter's next value, at the end of the body.
    pub(in crate::translate) fn next_turn(&mut self, variable: ValueId) -> Result<ValueId, Error> {
        self.with(BinaryOp::Add, variable, 1)
    }

    /// After a recorded loop: each scalar register in `registers` (its loop variables) takes
    /// the value of the first invocation that turned the most (`turns`, the last count).
    pub(in crate::translate) fn wave_after_loop(
        &mut self,
        turns: ValueId,
        registers: &[Operand],
    ) -> Result<(), Error> {
        let most = self.word(ValueKind::Subgroup(SubgroupOp::UnsignedMaximum, turns))?;
        let last = self.compare_values(Domain::Unsigned, EQUAL, turns, most)?;
        let first = self.word(ValueKind::FirstOn(last))?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        for register in registers {
            let Some(Slot::Value(value)) = self.registers.slot(*register).cloned() else {
                continue;
            };
            if !self.wave_scalar(*register, value)? {
                continue;
            }
            let wave = match self.program.value(value)?.ty {
                ValueType::Bool => {
                    let word = self.select(value, one, zero)?;
                    let there = self.shuffle(word, first)?;
                    self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, there, zero)?
                }
                _ => self.shuffle(value, first)?,
            };
            if let Some(slot) = self.registers.slot(*register) {
                *slot = Slot::Value(wave);
            }
        }
        Ok(())
    }
}
