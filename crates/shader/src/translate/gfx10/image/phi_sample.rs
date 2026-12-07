//! The sample of `phi_leaves.rs`, translated once for each leaf.

use super::phi_leaves::Leaf;
use crate::model::{Error, Instruction, Operand, ShapedImage, ValueId};
use crate::translate::Translator;
use crate::translate::registers::Slot;

impl Translator<'_> {
    /// Sets the registers from `operand` to `words`, and gives what they held.
    fn lend(&mut self, operand: Operand, words: &[ValueId]) -> Vec<(Operand, Slot)> {
        let mut held = Vec::new();
        let Operand::Sgpr(base) = operand else {
            return held;
        };
        for (index, word) in (0u8..).zip(words) {
            let register = Operand::Sgpr(base.saturating_add(index));
            if let Some(slot) = self.registers.slot(register) {
                held.push((register, std::mem::replace(slot, Slot::Value(*word))));
            }
        }
        held
    }

    /// The sample translated once for each leaf: the leaf's words in the registers, the block's
    /// predicate narrowed by the leaf's path, the registers put back after.
    pub(super) fn phi_sample(
        &mut self,
        instruction: &Instruction,
        control: ShapedImage,
        leaves: Vec<Leaf>,
    ) -> Result<(), Error> {
        let block = self.active;
        for leaf in leaves {
            let mut held = Vec::new();
            for (operand, words) in [
                (instruction.sources[0], &leaf.image),
                (instruction.sources[1], &leaf.sampler),
            ] {
                if let Some(words) = words {
                    held.extend(self.lend(operand, words));
                }
            }
            let mut here = block;
            for (condition, taken) in &leaf.path {
                let condition = match taken {
                    true => *condition,
                    false => self.not(*condition)?,
                };
                here = self.and(here, condition)?;
            }
            self.active = here;
            let done = self.shaped_image(instruction, control);
            self.active = block;
            for (register, slot) in held {
                if let Some(now) = self.registers.slot(register) {
                    *now = slot;
                }
            }
            done?;
        }
        Ok(())
    }
}
