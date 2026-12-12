//! What a draw's first pass (`draw_looks.rs`) needs besides the draw: the stamps it looks
//! since, the ends of kept indices, a place for the words it reads, and its batch of looks.
//! On one thread the read pool is all of that (`Pool`). On the looking stage of the binding
//! threads (`docs/waves/BIND-FL.md`) it is `Looking`, which keeps nothing of the pool's: the
//! stamps are those of its own last answers, which are the ones the reads keep their bytes with
//! once they take them (or older, which the reads still take: `look_batch::answered`), and the
//! ends are those the reads leave in `IndexEnds` as they keep index bytes.

use std::sync::{Arc, Mutex, PoisonError};

use ash::vk;
use os::GuestAccess;
use os::watch::Stamp;

use super::draw_words::{DrawPart, DrawWords};
use super::look_batch::{Answers, Look, LookBatch};
use super::look_frame::FrameLooks;
use super::pool::Pool;
use crate::services::kept::KeyMap;

/// Which of the pool's kept ranges a look is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kept {
    /// Vertex streams and indices.
    Streams,
    /// Copied storage buffers.
    Buffers,
}

/// A range: its address and length.
type Range = (u64, u64);

/// More entries than this in a map, and it starts again.
const LIMIT: usize = 1 << 16;

pub(super) trait FirstPass {
    /// The stamp a look of `at` is made since.
    fn since(&mut self, kept: Kept, at: Range) -> Option<Stamp>;
    /// The least and greatest index of the kept index bytes of `at`, when known.
    fn index_ends(&mut self, at: Range, kind: vk::IndexType) -> Option<Option<(u32, u32)>>;
    fn words(&mut self) -> &mut DrawWords;
    /// Makes the draw's looks, in one call.
    fn batch(&mut self, memory: &dyn GuestAccess, looks: Vec<Look>);
    /// Answers a texture's `look` with no look, when an answer of this frame still holds
    /// (the looking stage's, `look_frame.rs`); `false`: it goes in the batch.
    fn kept_look(&mut self, _memory: &dyn GuestAccess, _look: Look) -> bool {
        false
    }
}

impl FirstPass for Pool {
    fn since(&mut self, kept: Kept, at: Range) -> Option<Stamp> {
        match kept {
            Kept::Streams => self.streams.since(at),
            Kept::Buffers => self.buffers.since(at),
        }
    }
    fn index_ends(&mut self, at: Range, kind: vk::IndexType) -> Option<Option<(u32, u32)>> {
        self.kept_index_ends(at, kind)
    }
    fn words(&mut self) -> &mut DrawWords {
        &mut self.draw_words
    }
    fn batch(&mut self, memory: &dyn GuestAccess, looks: Vec<Look>) {
        self.looks.batch(memory, looks);
    }
}

/// The ends of index bytes the reads have kept, by range and width (32-bit or not), for the
/// looking stage; shared by the two stages, each holding it only for a lookup.
#[derive(Default)]
pub(super) struct IndexEnds(KeyMap<(u64, u64, bool), Option<(u32, u32)>>);

impl IndexEnds {
    /// The reads kept index bytes of `at` whose ends are `ends`.
    pub fn kept(shared: &Mutex<Self>, at: Range, kind: vk::IndexType, ends: Option<(u32, u32)>) {
        let mut map = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if map.0.len() >= LIMIT {
            map.0.clear();
        }
        map.0
            .insert((at.0, at.1, kind == vk::IndexType::UINT32), ends);
    }
}

/// The looking stage's own state: its words, its batch, and its last answers' stamps.
#[derive(Default)]
pub(super) struct Looking {
    words: DrawWords,
    looks: LookBatch,
    stamps: [KeyMap<Range, Stamp>; 2],
    /// The ranges this draw asked a stamp for, and which kept ranges they are.
    asked: Vec<(Kept, Range)>,
    pub ends: Arc<Mutex<IndexEnds>>,
    /// Texture answers kept for the frame (`look_frame.rs`).
    frame: FrameLooks,
}

/// A draw's first pass, made on the looking stage, for its reads on the other.
pub(super) struct Looked {
    pub words: DrawPart,
    pub answers: Answers,
}

impl Looking {
    /// A draw's first pass begins.
    pub fn begin(&mut self) {
        self.words.clear();
        self.looks.begin();
        self.asked.clear();
        self.frame.begin(crate::services::phases::presents());
    }

    /// The draw's first pass, made: what its reads take, and the stamps its answers give to
    /// the ranges asked for, for the next draws' looks.
    pub fn looked(&mut self) -> Looked {
        let answers = self.looks.take();
        for &(kept, at) in &self.asked {
            let answer = answers
                .iter()
                .find(|((address, count, _), _)| (*address, *count) == at);
            let Some(stamp) = answer.and_then(|(_, watched)| watched.stamp) else {
                continue;
            };
            let stamps = &mut self.stamps[kept as usize];
            if stamps.len() >= LIMIT {
                stamps.clear();
            }
            stamps.insert(at, stamp);
        }
        Looked {
            words: self.words.take_draw(),
            answers,
        }
    }
}

impl FirstPass for Looking {
    fn since(&mut self, kept: Kept, at: Range) -> Option<Stamp> {
        self.asked.push((kept, at));
        self.stamps[kept as usize].get(&at).copied()
    }
    fn index_ends(&mut self, at: Range, kind: vk::IndexType) -> Option<Option<(u32, u32)>> {
        let ends = self.ends.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (at.0, at.1, kind == vk::IndexType::UINT32);
        ends.0.get(&key).copied()
    }
    fn words(&mut self) -> &mut DrawWords {
        &mut self.words
    }
    fn batch(&mut self, memory: &dyn GuestAccess, looks: Vec<Look>) {
        self.looks.batch(memory, looks);
        self.frame.answered(memory, self.looks.answers());
    }
    fn kept_look(&mut self, memory: &dyn GuestAccess, look: Look) -> bool {
        let kept = self.frame.take(memory, look);
        kept.map(|watched| self.looks.answer(look, watched))
            .is_some()
    }
}

#[cfg(test)]
#[path = "tests/first_pass.rs"]
mod tests;
