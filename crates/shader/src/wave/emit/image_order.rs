//! A store's channels moved to where the slot's view keeps them (`model/store_order.rs`). The
//! order is a word of the params beside the slot's T# (`PARAM_STORE_ORDER_WORD`), which the
//! dispatch sets from the T#'s channel selects and the bound image's format: a run-time
//! value, so one module serves a target of any component order.

use rspirv::spirv::{Op, Word};

use super::Emitter;
use crate::constants::wave::{PARAM_SLOT_WORDS, PARAM_STORE_ORDER_WORD, PARAM_USER_WORDS};
use crate::model::Error;
use crate::model::store_order::STORE_IN_ORDER;

impl Emitter<'_> {
    /// The program's `channels` as the components slot `slot`'s view stores: each component
    /// takes the first channel that selects it, and `zero` when none does.
    pub(super) fn in_store_order(
        &mut self,
        slot: usize,
        channels: [Word; 4],
        (zero, component): (Word, Word),
    ) -> Result<[Word; 4], Error> {
        let at = PARAM_USER_WORDS + slot as u32 * PARAM_SLOT_WORDS + PARAM_STORE_ORDER_WORD;
        let place = self.u(at);
        let pointer = self.storage_word(self.io.params, place)?;
        let word = self.load(pointer)?;
        let plain = self.u(u32::from_le_bytes(STORE_IN_ORDER));
        let u32_ty = self.ty.u32;
        let order = self.op(Op::BitwiseXor, u32_ty, &[word, plain])?;
        let mut selects = [order; 4];
        for (channel, select) in selects.iter_mut().enumerate() {
            let (shift, byte) = (self.u(8 * channel as u32), self.u(0xff));
            let shifted = self.op(Op::ShiftRightLogical, u32_ty, &[order, shift])?;
            *select = self.op(Op::BitwiseAnd, u32_ty, &[shifted, byte])?;
        }
        let mut stored = [zero; 4];
        for (index, held) in stored.iter_mut().enumerate() {
            let wanted = self.u(index as u32);
            // The last channel is picked first, so the first that selects it is what stays.
            for channel in (0..4).rev() {
                let picks = self.test(Op::IEqual, selects[channel], wanted)?;
                *held = self.op(Op::Select, component, &[picks, channels[channel], *held])?;
            }
        }
        Ok(stored)
    }
}
