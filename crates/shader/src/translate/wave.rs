//! The wave a lane is in: its size, and the lane's place in it.
//!
//! In a compute program the hardware packs a group's threads into waves in the order of their
//! number in the group, x first, then y, then z (`x + X (y + Y z)`): lane `n` of wave `w` is
//! thread `w * size + n`. Vulkan's local invocation index is that same number, so the lane's
//! place is it modulo the wave size. In a pixel program the place depends on how the
//! hardware packed the quads, which nothing here knows, so it has no rule there.

use super::Translator;
use crate::constants::{COMPARE_NOT_EQUAL, FIELD_REGISTER, WAVE32_LANES};
use crate::model::{
    BinaryOp, Domain, Error, Input, Instruction, Operand, ShaderStage, ValueId, ValueKind,
};

impl Translator<'_> {
    /// Whether a lane mask is one register (gfx10's waves of 32).
    pub(super) fn wave32(&self) -> bool {
        self.binary.registers.wave_size == WAVE32_LANES
    }

    /// The lane's place in its wave: its number in the group modulo the wave size.
    pub(super) fn lane_place(&mut self, instruction: &Instruction) -> Result<ValueId, Error> {
        if self.binary.stage != ShaderStage::Compute {
            let reason = "the place of a lane in its wave is only known in a compute program";
            return Err(self.error(instruction, FIELD_REGISTER, reason));
        }
        let [width, height, depth] = self.binary.registers.workgroup_size;
        let mut index = self.word(ValueKind::Input(Input::ThreadId(0)))?;
        if height > 1 || depth > 1 {
            let y = self.word(ValueKind::Input(Input::ThreadId(1)))?;
            let mut rows = y;
            if depth > 1 {
                let z = self.word(ValueKind::Input(Input::ThreadId(2)))?;
                let z_rows = self.with(BinaryOp::Multiply, z, height)?;
                rows = self.binary(BinaryOp::Add, y, z_rows)?;
            }
            let across = self.with(BinaryOp::Multiply, rows, width)?;
            index = self.binary(BinaryOp::Add, index, across)?;
        }
        let lanes = self.binary.registers.wave_size;
        self.with(BinaryOp::And, index, lanes - 1)
    }

    /// This lane's bit of a mask held as a word in a wave of 32: bit `place`.
    pub(super) fn lane_bit(
        &mut self,
        instruction: &Instruction,
        word: ValueId,
    ) -> Result<ValueId, Error> {
        let place = self.lane_place(instruction)?;
        let shifted = self.binary(BinaryOp::ShiftRightLogical, word, place)?;
        let bit = self.with(BinaryOp::And, shifted, 1)?;
        let zero = self.constant(0)?;
        self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, bit, zero)
    }

    /// Whether a 32-bit operation in a wave of 32 works on lane masks: it writes EXEC, or a
    /// source is EXEC or holds a lane mask. Otherwise it works on words.
    pub(super) fn on_masks(&self, instruction: &Instruction, sources: usize) -> bool {
        let mask = |operand: Operand| operand == Operand::ExecLo || self.holds_mask(operand);
        self.wave32()
            && (instruction.destination == Operand::ExecLo
                || instruction.sources[..sources].iter().any(|s| mask(*s)))
    }
}
