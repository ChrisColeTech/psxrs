//! A loop being translated.

use crate::model::ValueId;

/// A loop being translated: its header's byte offset and the predicate under which the lane
/// goes round again, the OR of the backward branches met so far.
pub(in crate::translate) struct Frame {
    pub header: usize,
    pub again: ValueId,
    /// The lane's predicate at the header (a loop variable) and the one it arrived with.
    pub entered: (ValueId, ValueId),
    /// Why every thread of the group must turn the loop as often, if it must: the body has a
    /// group barrier (`shared.rs`) or reads another lane (`dpp.rs`).
    pub together: Option<&'static str>,
    /// Every reason the loop must turn together is a vote or a read of another lane, which a
    /// loop that turns until no thread of the group wants another turn serves
    /// (`group_again`); a group barrier is not (some thread would reach it that didn't).
    pub by_votes: bool,
}
