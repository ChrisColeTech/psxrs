//! A gfx7 wave-64 compute program's lane mask in an SGPR pair whose low register a word has
//! since replaced (docs/waves/W2c.md §6). The translator keeps a mask's lane bit in the pair's
//! low register; in such a program it keeps it in the high one too, where it stands for the
//! high word's bits: lanes 32-63. A 32-bit write over the low register leaves the console's
//! high word, so the pair read as a mask is, for lane `l`, bit `l` of the word for lanes 0-31
//! and the kept bit for lanes 32-63, which is what GCN reads (First Light's `a2fcc356` saves
//! M0 in `s18` and then reads `s[18:19]` as its loop's exit mask, `s_andn2_b64 s[4:5],
//! s[18:19], exec`). A word read of the high register still holds no word, and is refused.

use super::super::Translator;
use super::super::registers::Slot;
use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL};
use crate::model::{
    BinaryOp, Domain, Error, Generation, Instruction, Operand, ShaderStage, ValueId, ValueType,
};

impl Translator<'_> {
    /// Whether mask pairs keep the lane bit in their high register too.
    pub(in crate::translate) fn pairs_keep_high(&self) -> bool {
        self.binary.generation == Generation::Gfx7
            && self.binary.stage == ShaderStage::Compute
            && !self.wave32()
    }

    /// After a mask was written to the pair `index`, `index + 1`: the high register keeps it.
    pub(in crate::translate) fn keep_high(&mut self, index: u8) {
        let high = Operand::Sgpr(index.saturating_add(1));
        self.forget(high);
        let low = self.registers.sgpr.get(usize::from(index)).cloned();
        if let (true, Some(Slot::Value(mask)), Some(slot)) =
            (self.pairs_keep_high(), low, self.registers.slot(high))
        {
            *slot = Slot::Value(mask);
        }
    }

    /// This lane's bit of the pair `operand` (a low SGPR) when it holds a 32-bit word `word`
    /// and its high register a kept mask bit; `None` otherwise.
    pub(in crate::translate) fn pair_mask(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        word: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        let Operand::Sgpr(index) = operand else {
            return Ok(None);
        };
        let high = self.registers.sgpr.get(usize::from(index) + 1).cloned();
        let Some(Slot::Value(high)) = high.filter(|_| index % 2 == 0 && self.pairs_keep_high())
        else {
            return Ok(None);
        };
        let types = (self.program.value(word)?.ty, self.program.value(high)?.ty);
        if types != (ValueType::U32, ValueType::Bool) {
            return Ok(None);
        }
        let place = self.lane_place(instruction)?;
        let low = self.with(BinaryOp::And, place, u32::BITS - 1)?;
        let shifted = self.binary(BinaryOp::ShiftRightLogical, word, low)?;
        let bit = self.with(BinaryOp::And, shifted, 1)?;
        let zero = self.constant(0)?;
        let set = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, bit, zero)?;
        let half = self.constant(u32::BITS)?;
        let in_low = self.compare_values(Domain::Unsigned, COMPARE_LESS, place, half)?;
        self.select(in_low, set, high).map(Some)
    }

    /// Whether `key` holds a lane bit (a `Bool`).
    pub(in crate::translate) fn slot_is_mask(&self, key: Operand) -> bool {
        let slot = match key {
            Operand::Sgpr(index) => self.registers.sgpr.get(usize::from(index)),
            _ => None,
        };
        let value = |id: &ValueId| self.program.values.get(id.0 as usize);
        matches!(slot, Some(Slot::Value(id)) if value(id).is_some_and(|it| it.ty == ValueType::Bool))
    }

    /// Before a loop: a pair `key` that the body turns from word to mask starts as the mask
    /// it reads as (`pair_mask`), so the loop carries one mask. True when it was turned.
    pub(in crate::translate) fn pair_to_mask(
        &mut self,
        header: &Instruction,
        key: Operand,
    ) -> Result<bool, Error> {
        let Some(Slot::Value(word)) = self.registers.slot(key).cloned() else {
            return Ok(false);
        };
        let Some(mask) = self.pair_mask(header, key, word)? else {
            return Ok(false);
        };
        if let Some(slot) = self.registers.slot(key) {
            *slot = Slot::Value(mask);
        }
        Ok(true)
    }
}
