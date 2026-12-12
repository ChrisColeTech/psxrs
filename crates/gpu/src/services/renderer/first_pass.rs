//! A draw's first pass on a stage of its own (FLWIN-REF L3): the looks stage (`gpu-looks`)
//! makes it from the state here, and hands the binding stage (`gpu-binds`) the draw's words,
//! set-ups and batched answers (`FirstPass`), which take the place of its own first pass.
//!
//! A look compares a range with the stamp its kept bytes have, and those are the binding
//! stage's. It publishes, after each draw, the stamp of every range the draw's first pass
//! asked about, and the least and greatest index of kept index bytes (`Published`); the looks
//! stage asks those. A stamp that moved since is no wrong answer: the binding stage takes a
//! batched answer only for exactly its range and stamp, and looks by itself otherwise.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use ash::vk;
use os::watch::Stamp;

use super::draw_words::DrawWords;
use super::look_batch::LookBatch;
use super::pool::Pool;

/// A range: its address and length.
type Range = (u64, u64);

/// What the first pass asked about, so the binding stage publishes it after the draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Stream(Range),
    Buffer(Range),
    Index(Range, vk::IndexType),
}

/// What a first pass needs besides guest memory: the kept stamps, and where its words and
/// answers go.
pub(super) trait FirstPassState {
    fn stream_since(&mut self, at: Range) -> Option<Stamp>;
    fn buffer_since(&mut self, at: Range) -> Option<Stamp>;
    fn index_ends(&mut self, at: Range, kind: vk::IndexType) -> Option<Option<(u32, u32)>>;
    fn words(&mut self) -> &mut DrawWords;
    fn looks(&mut self) -> &mut LookBatch;
}

impl FirstPassState for Pool {
    fn stream_since(&mut self, at: Range) -> Option<Stamp> {
        self.streams.since(at)
    }
    fn buffer_since(&mut self, at: Range) -> Option<Stamp> {
        self.buffers.since(at)
    }
    fn index_ends(&mut self, at: Range, kind: vk::IndexType) -> Option<Option<(u32, u32)>> {
        self.kept_index_ends(at, kind)
    }
    fn words(&mut self) -> &mut DrawWords {
        &mut self.draw_words
    }
    fn looks(&mut self) -> &mut LookBatch {
        &mut self.looks
    }
}

type Ends = (vk::IndexType, Option<(u32, u32)>);

/// The binding stage's kept stamps and index ends, as the looks stage sees them.
#[derive(Default)]
pub(super) struct Published {
    streams: HashMap<Range, Stamp>,
    buffers: HashMap<Range, Stamp>,
    ends: HashMap<Range, (Stamp, Ends)>,
}

/// The most ranges published of each kind; past it, all of that kind are let go.
const MOST: usize = 1 << 15;

fn set(map: &mut HashMap<Range, Stamp>, at: Range, stamp: Option<Stamp>) {
    match stamp {
        Some(stamp) => {
            if map.len() >= MOST {
                map.clear();
            }
            map.insert(at, stamp);
        }
        None => _ = map.remove(&at),
    }
}

impl Published {
    /// After a draw on the binding stage: the stamps (and index ends) `pool` now has for what
    /// the draw's first pass asked about.
    pub fn note(&mut self, pool: &mut Pool, asked: &[Asked]) {
        for &asked in asked {
            match asked {
                Asked::Stream(at) => set(&mut self.streams, at, pool.streams.since(at)),
                Asked::Buffer(at) => set(&mut self.buffers, at, pool.buffers.since(at)),
                Asked::Index(at, kind) => {
                    let stamp = pool.streams.since(at);
                    set(&mut self.streams, at, stamp);
                    match (stamp, pool.kept_index_ends(at, kind)) {
                        (Some(stamp), Some(ends)) => {
                            self.ends.insert(at, (stamp, (kind, ends)));
                        }
                        _ => _ = self.ends.remove(&at),
                    }
                }
            }
        }
        if self.ends.len() >= MOST {
            self.ends.clear();
        }
    }
}

/// A draw's first pass as the looks stage made it, for the binding stage.
pub(super) struct FirstPass {
    pub words: DrawWords,
    pub looks: LookBatch,
    pub asked: Vec<Asked>,
}

/// The looks stage's own state.
#[derive(Default)]
pub(super) struct LooksState {
    words: DrawWords,
    looks: LookBatch,
    asked: Vec<Asked>,
    pub published: Arc<Mutex<Published>>,
}

impl LooksState {
    fn published(&self) -> std::sync::MutexGuard<'_, Published> {
        self.published
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The draw's first pass, handed over; nothing of it stays here but the set-ups.
    pub fn handed(&mut self) -> FirstPass {
        FirstPass {
            words: self.words.handed(),
            looks: std::mem::take(&mut self.looks),
            asked: std::mem::take(&mut self.asked),
        }
    }
}

impl FirstPassState for LooksState {
    fn stream_since(&mut self, at: Range) -> Option<Stamp> {
        self.asked.push(Asked::Stream(at));
        self.published().streams.get(&at).copied()
    }
    fn buffer_since(&mut self, at: Range) -> Option<Stamp> {
        self.asked.push(Asked::Buffer(at));
        self.published().buffers.get(&at).copied()
    }
    fn index_ends(&mut self, at: Range, kind: vk::IndexType) -> Option<Option<(u32, u32)>> {
        self.asked.push(Asked::Index(at, kind));
        let published = self.published();
        let stamp = published.streams.get(&at).copied()?;
        let (made, (found_as, ends)) = published.ends.get(&at).copied()?;
        (made == stamp && found_as == kind).then_some(ends)
    }
    fn words(&mut self) -> &mut DrawWords {
        &mut self.words
    }
    fn looks(&mut self) -> &mut LookBatch {
        &mut self.looks
    }
}

#[cfg(test)]
#[path = "tests/first_pass.rs"]
mod tests;
