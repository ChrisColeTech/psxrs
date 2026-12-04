//! One `watch_many` per PS4 draw (S7c-1, `docs/waves/X9-PREPARE.md`). A draw's looks are only
//! known as its reads go (index ends set stream ranges; descriptors set textures), so the
//! ranges the last draw with the same two programs looked at seed one batched look when this
//! draw's reads begin, each since the stamp its kept bytes have now. A use takes a batched
//! answer only for exactly its range and stamp; any other use looks by itself. Answers are
//! dropped when the next draw's reads begin, so none crosses a draw or a CPU-visible point,
//! and none is used twice.

use os::GuestAccess;
use os::watch::{Stamp, Watched};

use crate::constants::LOOK_PLANS;
use crate::services::kept::Kept;
use crate::services::measured::{Span, spent};
use crate::services::renderer::request::TextureKey;

/// A range a draw looked at: a stream's or indices' (since their kept bytes' stamp), or a
/// texture's (since its kept image's, found by its key).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::services::renderer) enum Planned {
    Range(u64, u64),
    Texture(TextureKey, u64, u64),
}

type Look = (u64, u64, Option<Stamp>);

pub(in crate::services::renderer) struct LookBatch {
    /// The looks of the last draw of each pair of programs, by the modules' identity.
    plans: Kept<(usize, usize), Vec<Planned>>,
    key: Option<(usize, usize)>,
    answers: Vec<(Look, Watched)>,
    used: Vec<Planned>,
}

impl Default for LookBatch {
    fn default() -> Self {
        Self {
            plans: Kept::new(LOOK_PLANS),
            key: None,
            answers: Vec::new(),
            used: Vec::new(),
        }
    }
}

impl LookBatch {
    /// A draw's reads begin: the last draw's looks are kept as the plan of its programs, no
    /// answer of it is left, and this draw's plan, when there is one, is given back.
    pub fn begin(&mut self, key: (usize, usize)) -> Vec<Planned> {
        if let Some(last) = self.key.take()
            && !self.used.is_empty()
        {
            self.plans.add(last, std::mem::take(&mut self.used));
        }
        self.used.clear();
        self.answers.clear();
        self.key = Some(key);
        self.plans
            .get(&key)
            .map(|plan| plan.to_vec())
            .unwrap_or_default()
    }

    /// Each planned range with the stamp its use would look since now: a range's kept bytes'
    /// (`range`), or a texture's kept image's (`texture`).
    pub fn since(
        plan: &[Planned],
        range: impl Fn((u64, u64)) -> Option<Stamp>,
        texture: impl Fn(&TextureKey, u64) -> Option<Stamp>,
    ) -> Vec<Look> {
        let since = |planned: &Planned| match *planned {
            Planned::Range(address, count) => (address, count, range((address, count))),
            Planned::Texture(key, address, count) => (address, count, texture(&key, count)),
        };
        plan.iter().map(since).collect()
    }

    /// Looks at every planned range in one call.
    pub fn batch(&mut self, memory: &dyn GuestAccess, looks: Vec<Look>) {
        if looks.is_empty() {
            return;
        }
        let answers = spent(Span::Looks, || memory.watch_many(&looks));
        self.answers = looks.into_iter().zip(answers).collect();
    }

    /// The answer for one use: the batched one for exactly this range and stamp, taken once,
    /// or a look of its own.
    pub fn look(&mut self, memory: &dyn GuestAccess, look: Look, planned: Planned) -> Watched {
        self.used.push(planned);
        if let Some(at) = self
            .answers
            .iter()
            .position(|(batched, _)| *batched == look)
        {
            return self.answers.swap_remove(at).1;
        }
        let (address, count, since) = look;
        spent(Span::Looks, || memory.watch(address, count, since))
    }
}

#[cfg(test)]
#[path = "tests/look_batch.rs"]
mod tests;
