//! One `watch_many` per PS4 draw (cut 1, `docs/waves/X9-PRESENT.md`). The draw's first pass
//! (`draw_looks.rs`) works out from its descriptors every range it will read, each since a
//! stamp, and looks at all of them in one call before any is read. A use takes a batched
//! answer for its range, once; any other use (a range the first pass could not work out, or
//! whose answer can't say what the use asks) looks by itself. Answers are dropped when the next
//! draw's reads begin, so none crosses a draw or a CPU-visible point, and none is used twice.
//!
//! The first pass may run a stage ahead of the reads (`docs/waves/BIND-FL.md`), so it may look
//! since an older stamp than the one the use's kept bytes have by then. An answer is still the
//! use's when it says as much (`answered`).

use os::GuestAccess;
use os::watch::{Stamp, Watched};

use crate::services::measured::{Span, spent};

/// A look: the range's address and length, and the stamp it is compared with.
pub(in crate::services::renderer) type Look = (u64, u64, Option<Stamp>);

/// A draw's looks with their answers, in the order they were made.
pub(in crate::services::renderer) type Answers = Vec<(Look, Watched)>;

#[derive(Default)]
pub(in crate::services::renderer) struct LookBatch {
    answers: Answers,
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
        self.answers.extend(looks.into_iter().zip(answers));
    }

    /// An answer this draw takes with no look (`look_frame.rs`).
    pub fn answer(&mut self, look: Look, watched: Watched) {
        self.answers.push((look, watched));
    }

    /// The draw's answers so far.
    pub fn answers(&self) -> &Answers {
        &self.answers
    }

    /// The draw's answers, taken (a first pass made on another thread hands them on).
    pub fn take(&mut self) -> Answers {
        std::mem::take(&mut self.answers)
    }

    /// Answers made by the draw's first pass elsewhere, for its reads here.
    pub fn put(&mut self, answers: Answers) {
        self.answers = answers;
    }

    /// The answer for one use: the batched one for this range that says what it asks, taken
    /// once, or a look of its own.
    pub fn look(&mut self, memory: &dyn GuestAccess, look: Look) -> Watched {
        let exact = self
            .answers
            .iter()
            .position(|(batched, _)| *batched == look);
        let at = exact.or_else(|| {
            let says =
                |(batched, watched): &(Look, Watched)| answered(*batched, *watched, look).is_some();
            self.answers.iter().position(says)
        });
        if let Some(at) = at {
            let (batched, watched) = self.answers.swap_remove(at);
            return answered(batched, watched, look).unwrap_or(watched);
        }
        let (address, count, since) = look;
        spent(Span::LoneLooks, || memory.watch(address, count, since))
    }
}

/// What the look `batched`, answered `watched`, says for a use that asks `wanted` of the same
/// range: the answer itself for the same stamp; for a use with no stamp, its stamp and not
/// "unchanged" (what a look since nothing answers); for a later stamp `Y` than the look's `X`,
/// made before the look, "unchanged" when the look found nothing written since `X` (then
/// nothing was written since `Y` either). `None` when it can't say.
pub(in crate::services::renderer) fn answered(
    batched: Look,
    watched: Watched,
    wanted: Look,
) -> Option<Watched> {
    let (address, count, since) = batched;
    if (address, count) != (wanted.0, wanted.1) {
        return None;
    }
    match (since, wanted.2, watched.stamp) {
        (since, wanted, _) if since == wanted => Some(watched),
        (_, None, Some(_)) => Some(Watched {
            unchanged: false,
            ..watched
        }),
        (Some(since), Some(wanted), Some(now)) => {
            let later = |a: Stamp, b: Stamp| a.layout == b.layout && a.epoch <= b.epoch;
            let covers = watched.unchanged && later(since, wanted) && wanted.epoch < now.epoch;
            covers.then_some(watched)
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "tests/look_batch.rs"]
mod tests;
