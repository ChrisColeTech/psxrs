//! A sum shifted right by a constant that isn't an exact division: `(x + 8 * group) >> 1`.
//! Threads then share values, so no address arithmetic may use it; only a texel store's
//! coordinate takes it (`dispatch_texels.rs`).

use super::{ThreadAddress, ThreadAddresses};
use crate::model::{BinaryOp, ValueId, ValueKind};

impl ThreadAddresses {
    /// The sum and the shift of a value that is a sum shifted right by a constant, when that
    /// isn't an exact division. The sum must not wrap, so the shift is of the true sum.
    pub(super) fn floor(&self, kind: &ValueKind) -> Option<(ThreadAddress, u32)> {
        let ValueKind::Binary {
            op: BinaryOp::ShiftRightLogical,
            left,
            right,
        } = kind
        else {
            return None;
        };
        let (sum, count) = (self.get(*left)?, self.get(*right)?);
        sum.last(self.largest)?;
        // As in the module, only the low five bits of a shift's count are used.
        count.is_constant().then_some((sum, count.base & 31))
    }

    /// The sum and the shift of a coordinate that is a sum shifted right (see `floors`).
    pub fn floor_of(&self, id: ValueId) -> Option<(ThreadAddress, u32)> {
        self.floors.get(id.0 as usize).copied().flatten()
    }
}
