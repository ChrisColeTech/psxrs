//! A mask that a write of another type replaced (`kept_words.rs`). GTA VI's switches keep a
//! word where a mask was; First Light's loop header does the reverse: an SEL selects EXEC or 0
//! into an SGPR pair (`s_cselect_b64 s[32:33], exec, 0`), and the loop body's texture load then
//! writes the pair a word. The exit test reads the pair as a mask again, on the side of the
//! `s_cbranch_execz` the body is not run from.
//!
//! A mask is one lane's bit, so the read recovers it when this lane reaches it on the other
//! side of a part of the write's predicate: unlike a word, no whole-wave agreement is needed.
//! The lane's own writes are already guarded by EXEC, and a lane that is off there has its
//! effects masked.

use super::Translator;
use crate::model::{Error, Operand, ValueId, ValueType};

/// The mask `operand` held before a word replaced it: the register now holds `value`, written
/// under the predicates `guards`.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::translate) struct KeptMask {
    operand: Operand,
    value: ValueId,
    guards: Vec<ValueId>,
    mask: ValueId,
}

impl Translator<'_> {
    /// Records, after a write stored `value`, the mask it replaced, and drops any record for
    /// the register when the write was not word over mask.
    pub(in crate::translate) fn keep_mask(
        &mut self,
        operand: Operand,
        old: Option<ValueId>,
        (value, stored, guard): (ValueId, ValueId, ValueId),
    ) {
        let masks = &mut self.registers.kept.masks;
        let index = masks.iter().position(|it| it.operand == operand);
        let earlier = index.map(|index| masks.swap_remove(index));
        let Some(old) = old else { return };
        let old_is_mask = matches!(self.program.value(old).map(|it| it.ty), Ok(ValueType::Bool));
        let new_is_word =
            matches!(self.program.value(value).map(|it| it.ty), Ok(ty) if ty != ValueType::Bool);
        let kept = match earlier {
            Some(mut kept) if kept.value == old && new_is_word => {
                kept.value = stored;
                kept.guards.push(guard);
                Some(kept)
            }
            _ if old_is_mask && new_is_word && stored == value => Some(KeptMask {
                operand,
                value,
                guards: vec![guard],
                mask: old,
            }),
            _ => None,
        };
        self.registers.kept.masks.extend(kept);
    }

    /// The mask `operand` held before the word it now holds (`value`), when this lane's block
    /// is on the other side of a part of every write's predicate.
    pub(in crate::translate) fn kept_mask(
        &self,
        operand: Operand,
        value: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        let Some(kept) = self
            .registers
            .kept
            .masks
            .iter()
            .find(|it| it.operand == operand && it.value == value)
        else {
            return Ok(None);
        };
        let active = self.parts(self.active);
        let excluded = |guard: &ValueId| {
            let guard = self.parts(*guard);
            active
                .iter()
                .any(|side| guard.iter().any(|part| self.complementary(*side, *part)))
        };
        Ok(kept.guards.iter().all(excluded).then_some(kept.mask))
    }
}
