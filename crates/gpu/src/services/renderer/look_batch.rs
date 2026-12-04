//! One `watch_many` per PS4 draw (cut 1, `docs/waves/X9-PRESENT.md`). The draw's first pass
//! (`draw_looks.rs`) works out from its descriptors every range it will read, each since the
//! stamp its kept bytes have now, and looks at all of them in one call before any is read. A
//! use takes a batched answer only for exactly its range and stamp; any other use (a range the
//! first pass could not work out, or whose kept stamp changed since) looks by itself. Answers
//! are dropped when the next draw's reads begin, so none crosses a draw or a CPU-visible
//! point, and none is used twice.

use os::GuestAccess;
use os::watch::{Stamp, Watched};

use crate::services::measured::{Span, spent};

/// A look: the range's address and length, and the stamp it is compared with.
pub(in crate::services::renderer) type Look = (u64, u64, Option<Stamp>);

#[derive(Default)]
pub(in crate::services::renderer) struct LookBatch {
    answers: Vec<(Look, Watched)>,
}

impl LookBatch {
    /// A draw's reads begin: no answer of an earlier draw is left.
    pub fn begin(&mut self) {
        self.answers.clear();
    }

    /// Looks at every range of `looks` in one call.
    pub fn batch(&mut self, memory: &dyn GuestAccess, looks: Vec<Look>) {
        if looks.is_empty() {
            return;
        }
        let answers = spent(Span::Looks, || memory.watch_many(&looks));
        self.answers = looks.into_iter().zip(answers).collect();
    }

    /// The answer for one use: the batched one for exactly this range and stamp, taken once,
    /// or a look of its own.
    pub fn look(&mut self, memory: &dyn GuestAccess, look: Look) -> Watched {
        if let Some(at) = self
            .answers
            .iter()
            .position(|(batched, _)| *batched == look)
        {
            return self.answers.swap_remove(at).1;
        }
        let (address, count, since) = look;
        spent(Span::LoneLooks, || memory.watch(address, count, since))
    }
}

#[cfg(test)]
#[path = "tests/look_batch.rs"]
mod tests;
