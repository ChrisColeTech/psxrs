//! Lane masks the hardware makes with EXEC: the bit of a compare is its outcome ANDed with the
//! lane's EXEC bit, so a lane that is off at the compare has 0 there (`v_cmp_*`, a carry-out).
//! The translator marks each such bit it makes (`exec_masked`), so a ballot read inside a loop
//! (`gfx10/lanes/ballot.rs`) can tell a mask that is 0 for a lane that left the loop from one
//! that isn't (`s_not_b64` of a mask is 1 for a lane that is off, and a mask written before the
//! loop keeps the bits of lanes that were on then).
//!
//! **Assumption (ours; the loop translation's own, `iterate.rs`):** a lane whose loop predicate
//! is false at a loop's header has EXEC off in the hardware for the whole turn, and stays
//! off in later ones. The translator drops everything such a lane does in the loop, which is
//! only right if the hardware's EXEC bit is 0 there (nothing in a translated loop turns it on).

use super::Translator;
use crate::model::{Error, Instruction, LogicOp, ValueId, ValueKind};

/// How many values of one mask are looked at.
const BUDGET: u32 = 256;

impl Translator<'_> {
    /// `outcome` for the lanes that are on in EXEC, marked as a bit EXEC masked.
    pub(super) fn masked_outcome(
        &mut self,
        instruction: &Instruction,
        outcome: ValueId,
    ) -> Result<ValueId, Error> {
        let lane = self.exec(instruction)?;
        let result = self.and(lane, outcome)?;
        // With every lane on there is no lane that is off, and nothing to say about one.
        if self.known(lane) != Some(true) {
            self.exec_masked.insert(result);
        }
        Ok(result)
    }

    /// `bit` for a ballot inside open loops: when the hardware's bit is 0 for a lane that left
    /// any of them (`zero_when_off`), the bit ANDed with each loop's predicate at its header
    /// (the translator's formula may be 1 for such a lane, where the hardware's EXEC masked
    /// it). `None` when the mask isn't shown to be that.
    pub(super) fn without_left_lanes(&mut self, bit: ValueId) -> Result<Option<ValueId>, Error> {
        let headers: Vec<ValueId> = self.frames.iter().map(|frame| frame.entered.0).collect();
        if headers.is_empty() || !headers.iter().all(|h| self.zero_when_off(bit, *h)) {
            return Ok(None);
        }
        let mut cut = bit;
        for header in headers {
            cut = self.and(cut, header)?;
        }
        Ok(Some(cut))
    }

    /// Whether the hardware's bit for `bit` is 0 for a lane that is off for the whole of the
    /// current turn of the loop whose header variable is `header`: the bit is made of
    /// ANDs, ORs and XORs of EXEC-masked bits made in this turn (a value after the loop's
    /// header variable; one made before it, or carried round, was made while the lane was on),
    /// where an AND needs one side to be that and the others both. A select's value is one of
    /// its two, so both must be. Nothing else is: not a NOT, not a flag.
    pub(super) fn zero_when_off(&self, bit: ValueId, header: ValueId) -> bool {
        let mut budget = BUDGET;
        self.zero_off(bit, header, &mut budget)
    }

    fn zero_off(&self, bit: ValueId, header: ValueId, budget: &mut u32) -> bool {
        let Some(left) = budget.checked_sub(1) else {
            return false;
        };
        *budget = left;
        if bit.0 > header.0 && self.exec_masked.contains(&bit) {
            return true;
        }
        match self.kind_of(bit) {
            Some(ValueKind::Logic {
                op: LogicOp::And,
                left,
                right,
            }) => self.zero_off(*left, header, budget) || self.zero_off(*right, header, budget),
            Some(ValueKind::Logic { left, right, .. }) => {
                self.zero_off(*left, header, budget) && self.zero_off(*right, header, budget)
            }
            Some(ValueKind::Select {
                if_true, if_false, ..
            }) => {
                self.zero_off(*if_true, header, budget) && self.zero_off(*if_false, header, budget)
            }
            Some(ValueKind::Flag(false)) => true,
            _ => false,
        }
    }
}
