//! The 64-bit scalar operations on masks, as operations on one lane's bit. Each sets SCC to
//! "the result is not zero", which for the lane followed is its bit.

use super::Translator;
use crate::constants::MASK_ALL_LANES;
use crate::model::{Error, Instruction, LogicOp, Operand};

impl Translator<'_> {
    pub(super) fn mask_binary(
        &mut self,
        instruction: &Instruction,
        op: LogicOp,
        invert_right: bool,
        invert_result: bool,
    ) -> Result<(), Error> {
        let left = self.mask(instruction, instruction.sources[0])?;
        let from_left = self.take_doubts();
        let mut right = self.mask(instruction, instruction.sources[1])?;
        let from_right = self.take_doubts();
        if invert_right {
            right = self.not(right)?;
        }
        self.doubts.read = match op {
            LogicOp::And => self.and_doubts((left, from_left), (right, from_right)),
            _ => [from_left, from_right].concat(),
        };
        let mut result = match op {
            LogicOp::And => self.and(left, right)?,
            LogicOp::Or => self.or(left, right)?,
            LogicOp::Xor => self.xor(left, right)?,
        };
        if invert_result {
            result = self.not(result)?;
        }
        self.write_mask(instruction, instruction.destination, result)?;
        self.set_scc(instruction, result)
    }

    /// `s_cselect` of two masks.
    pub(super) fn mask_select(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let condition = self.mask(instruction, Operand::Scc)?;
        let if_true = self.mask(instruction, instruction.sources[0])?;
        let if_false = self.mask(instruction, instruction.sources[1])?;
        let value = self.select(condition, if_true, if_false)?;
        self.write_mask(instruction, instruction.destination, value)
    }

    /// `s_mov_b64`: a lane mask, or the two words of a 64-bit integer such as a pointer.
    pub(super) fn move64(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (source, destination) = (instruction.sources[0], instruction.destination);
        if let (Operand::Sgpr(from), Operand::Sgpr(to)) = (source, destination)
            && !self.holds_mask(source)
        {
            let low = self.read(instruction, source)?;
            let high = self.read(instruction, Operand::Sgpr(from.saturating_add(1)))?;
            self.write(instruction, destination, low)?;
            return self.write(instruction, Operand::Sgpr(to.saturating_add(1)), high);
        }
        // A constant that is no whole mask (none or all lanes) is a 64-bit integer: an inline
        // one sign-extended, a literal (bit 31 clear, the decoder's rule) the same.
        if let (Operand::Constant(word), Operand::Sgpr(to)) = (source, destination)
            && word != 0
            && word != MASK_ALL_LANES
        {
            let high = if word >> 31 == 0 { 0 } else { u32::MAX };
            let (low, high) = (self.constant(word)?, self.constant(high)?);
            self.write(instruction, destination, low)?;
            return self.write(instruction, Operand::Sgpr(to.saturating_add(1)), high);
        }
        let value = self.mask(instruction, source)?;
        self.write_mask(instruction, destination, value)
    }

    /// `s_and_saveexec_b64`: the destination gets EXEC, EXEC is ANDed with the source.
    pub(super) fn save_exec(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let source = self.mask(instruction, instruction.sources[0])?;
        let from_source = self.take_doubts();
        let exec = self.exec(instruction)?;
        self.write_mask(instruction, instruction.destination, exec)?;
        let from_exec = self.take_doubts();
        self.doubts.read = self.and_doubts((source, from_source), (exec, from_exec));
        let narrowed = self.and(source, exec)?;
        self.write_mask(instruction, Operand::ExecLo, narrowed)?;
        self.set_scc(instruction, narrowed)
    }
}
