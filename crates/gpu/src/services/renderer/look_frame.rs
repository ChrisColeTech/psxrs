//! One look per texture range a frame while its pages stay armed (`docs/waves/BIND-FL.md`
//! item 2, docs/09 §6.2). The looking stage keeps a texture look's answer when every page of
//! the range was armed by the write watch from before the look to after it
//! (`GuestAccess::armed_writes`, the same value both times). A later use of the range in the
//! same frame takes an answer with no look while the value is still the same: no page of the
//! range was disarmed by a write's fault, an import or a mapping change, and the device wrote
//! none of it, so nothing was written since before the look (`holds` says what follows). The
//! memory the value is asked through orders it as a look (`executor/deferred_access.rs`): what
//! is put off or in flight for the range lands or ends first. Answers go at the frame's end (a
//! present) and when there are too many.

use os::GuestAccess;
use os::watch::{Armed, Stamp, Watched};

use super::look_batch::{Answers, Look};
use crate::services::kept::KeyMap;

/// More kept answers than this, and they all go.
const LIMIT: usize = 1 << 14;

/// Uses answered with no look between two `lift frame looks` lines on stderr.
const EVERY: u64 = 1 << 20;

/// A look at a range since `since` answered `watched`, and nothing has written the range since
/// before that look: what a look since `wanted` would say now. Since a stamp of that look's or
/// later, or since a stamp its answer found unchanged from or later (same layout), nothing was
/// written: unchanged. Since nothing: the look's stamp, to be read. Otherwise: a look decides.
pub(super) fn holds(
    since: Option<Stamp>,
    watched: Watched,
    wanted: Option<Stamp>,
) -> Option<Watched> {
    let stamp = watched.stamp?;
    let Some(wanted) = wanted else {
        return Some(Watched {
            stamp: Some(stamp),
            unchanged: false,
        });
    };
    let from = |from: Stamp| from.layout == wanted.layout && from.epoch <= wanted.epoch;
    let unchanged = from(stamp) || (watched.unchanged && since.is_some_and(from));
    unchanged.then_some(Watched {
        stamp: Some(stamp),
        unchanged: true,
    })
}

#[derive(Default)]
pub(super) struct FrameLooks {
    /// By range: the look's stamp, its answer, and the value before and after it.
    kept: KeyMap<(u64, u64), (Option<Stamp>, Watched, Armed)>,
    /// This draw's texture looks not answered, with the value before their look.
    pending: Vec<(Look, Armed)>,
    /// The frame the kept answers were made in.
    frame: u64,
    /// Uses answered with no look, and answers kept, so far (`counts`).
    taken: u64,
    made: u64,
}

impl FrameLooks {
    /// A draw's first pass begins, in `frame`: a new frame's draws take nothing kept before.
    pub fn begin(&mut self, frame: u64) {
        self.pending.clear();
        if self.frame != frame {
            self.kept.clear();
            self.frame = frame;
        }
    }

    /// An answer for `look` with no look, when nothing wrote its range since a kept look;
    /// otherwise the look is noted, to be kept after the draw's batch.
    pub fn take(&mut self, memory: &dyn GuestAccess, look: Look) -> Option<Watched> {
        let (address, count, wanted) = look;
        let armed = memory.armed_writes(address, count);
        let kept = self.kept.get(&(address, count));
        let still = kept.filter(|(_, _, then)| armed == Some(*then));
        if let Some(answer) = still.and_then(|&(since, watched, _)| holds(since, watched, wanted)) {
            self.taken += 1;
            if self.taken.is_multiple_of(EVERY) {
                let (taken, made) = (self.taken, self.made);
                eprintln!("lift frame looks: {taken} texture uses took a kept answer, {made} kept");
            }
            return Some(answer);
        }
        if let Some(armed) = armed {
            self.pending.push((look, armed));
        }
        None
    }

    /// The draw's batch was answered: each pending look whose range was armed with the same
    /// value before and after it is kept for the rest of the frame.
    pub fn answered(&mut self, memory: &dyn GuestAccess, answers: &Answers) {
        for (look, before) in self.pending.drain(..) {
            let (address, count, since) = look;
            let Some(&(_, watched)) = answers.iter().find(|(made, _)| *made == look) else {
                continue;
            };
            if watched.stamp.is_none() || memory.armed_writes(address, count) != Some(before) {
                continue;
            }
            if self.kept.len() >= LIMIT {
                self.kept.clear();
            }
            self.kept.insert((address, count), (since, watched, before));
            self.made += 1;
        }
    }

    /// Uses answered with no look, and answers kept.
    #[cfg(test)]
    pub fn counts(&self) -> (u64, u64) {
        (self.taken, self.made)
    }
}

#[cfg(test)]
#[path = "tests/look_frame.rs"]
mod tests;
