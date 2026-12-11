//! The word a mask pair's high register held. A 64-bit mask written to an SGPR pair leaves
//! the high register with nothing readable (`masks.rs`), but a block the write's block can't
//! run with still reads the word the register held, as it does the low register's
//! (`kept_words.rs`): GTA VI loads a V# into four registers, a branch's one arm makes a mask
//! in s[8:9], and the other arm reads the V# again. gfx10 only.

use super::KeptWord;
use crate::model::{Error, Generation, Instruction, Operand, ValueId, ValueType};
use crate::translate::Translator;
use crate::translate::registers::Slot;

impl Translator<'_> {
    /// Notes that a mask is being written to the pair whose high register is `high`: the word
    /// it holds, or held before a mask over it, is kept under this block's predicate.
    pub(in crate::translate) fn keep_high_word(&mut self, high: Operand) -> Result<(), Error> {
        if self.binary.generation != Generation::Gfx10 {
            return Ok(());
        }
        let slot = self.registers.slot(high).cloned();
        let word = match slot {
            Some(Slot::Value(id)) if self.program.value(id)?.ty != ValueType::Bool => Some(id),
            Some(Slot::Entry(kind)) => Some(self.word(kind)?),
            _ => None,
        };
        let guard = self.active;
        let highs = &mut self.registers.kept.highs;
        let earlier = highs.iter().position(|it| it.operand == high);
        match (word, earlier) {
            (Some(word), _) => {
                if let Some(index) = earlier {
                    highs.swap_remove(index);
                }
                highs.push(KeptWord {
                    operand: high,
                    value: ValueId(0),
                    guards: vec![guard],
                    word,
                });
            }
            (None, Some(index)) => highs[index].guards.push(guard),
            (None, None) => {}
        }
        Ok(())
    }

    /// A write of `operand` replaces whatever its high-register record kept.
    pub(in crate::translate) fn drop_high(&mut self, operand: Operand) {
        self.registers.kept.highs.retain(|it| it.operand != operand);
    }

    /// The word a high register kept, when this block can't run in a wave that ran any of the
    /// mask writes over it; with the parts of the block's predicate whose proof read memory.
    pub(in crate::translate) fn high_word(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<Option<ValueId>, Error> {
        let Some(kept) = self
            .registers
            .kept
            .highs
            .iter()
            .find(|it| it.operand == operand)
        else {
            return Ok(None);
        };
        let mut quiet = Vec::new();
        for guard in &kept.guards {
            match self.excluded(*guard)? {
                Some(Some(part)) => quiet.push(part),
                Some(None) => {}
                None => return Ok(None),
            }
        }
        let word = kept.word;
        for part in quiet {
            self.note_quiet(part, instruction.offset);
        }
        Ok(Some(word))
    }
}
