//! The memory one compute module access names, and where in its binding it is.

use super::Place;
use crate::model::ValueId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryAccess {
    /// The buffer's or the image's binding in `ResourcePlan`.
    pub binding: u32,
    pub stores: bool,
    pub place: Place,
    /// With `idxen`: the record's index and the dword's first byte inside it.
    pub record: Option<(ValueId, ValueId)>,
    /// An `s_buffer_load`'s dword (`Program::scalar`): no record rule.
    pub scalar: bool,
    /// A texel load's own value (`ValueKind::Texel`), for `masked_loads.rs`.
    pub value: Option<ValueId>,
    /// A dword store's guard: where it runs (`dispatch_single.rs`).
    pub guard: Option<ValueId>,
    /// This load follows a store through the same V# in its stretch (`Program::reordered`).
    pub reordered: bool,
    /// The module checks the access against its V#'s range itself (`Program::range_checked`): its
    /// address is more than the dispatch's words and the thread's numbers make, and the check
    /// places it no more than that.
    pub guarded: bool,
}
