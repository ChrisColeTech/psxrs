//! What is worked out from kept bytes, kept with them (S7c-3, S7c-4): an integer stream's
//! words and an index range's least and greatest index. Each is a pure function of the exact
//! bytes (`Arc::ptr_eq` with the kept ones) and of how it was worked out, so it is handed out
//! again only for those bytes, which the write watch already proved unchanged; keeping other
//! bytes for the range drops it. Bytes a draw read are worked out each time.

use std::sync::Arc;

use ash::vk;

use super::{Held, KeptStreams, Pool, Range};
use crate::constants::STREAM_CACHE_BYTES;
use crate::services::measured::{Span, spent};
use crate::services::renderer::attributes::Integers;
use crate::services::renderer::request::StreamBytes;
use crate::services::renderer::vertex_range::index_ends as index_range;

/// How an integer stream's bytes become words: its format, stride and offset.
pub(in crate::services::renderer) type WordsKey = (Integers, u32, u32);

#[derive(Default)]
pub(super) struct Derived {
    words: Option<(WordsKey, Arc<[u8]>)>,
    ends: Option<(vk::IndexType, Option<(u32, u32)>)>,
}

impl Derived {
    /// The bytes it holds, counted against `STREAM_CACHE_BYTES` with the kept ones.
    pub(super) fn bytes(&self) -> usize {
        self.words.as_ref().map_or(0, |(_, words)| words.len())
    }
}

impl KeptStreams {
    /// The held range whose kept bytes are exactly `bytes`.
    fn holding(&mut self, at: Range, bytes: &Arc<[u8]>) -> Option<&mut Held> {
        let held = self.held.get_mut(&at);
        held.filter(|held| Arc::ptr_eq(&held.bytes, bytes))
    }

    /// Keeps `words`, made by `key`, with the kept `bytes` of `at`, counting them.
    fn keep_words(&mut self, at: Range, bytes: &Arc<[u8]>, key: WordsKey, words: &Arc<[u8]>) {
        let Some(held) = self.holding(at, bytes) else {
            return;
        };
        let before = held.derived.bytes();
        held.derived.words = Some((key, Arc::clone(words)));
        self.bytes = self.bytes - before + words.len();
        if self.bytes > STREAM_CACHE_BYTES {
            self.make_room();
        }
    }
}

impl Pool {
    /// An integer stream's bytes as words: for kept bytes that the watch handed this draw,
    /// their words, made once; for bytes this draw read, made now.
    pub(in crate::services::renderer) fn stream_words(
        &mut self,
        (at, bytes): (Range, &StreamBytes),
        key: WordsKey,
    ) -> StreamBytes {
        let (integers, stride, offset) = key;
        let kept = match bytes {
            StreamBytes::Read(read) => {
                return StreamBytes::Read(integers.words(read, stride, offset));
            }
            StreamBytes::Kept(kept) => kept,
        };
        let make = || -> Arc<[u8]> { integers.words(kept, stride, offset).into() };
        let Some(held) = self.streams.holding(at, kept) else {
            return StreamBytes::Kept(make());
        };
        if let Some((made_by, words)) = &held.derived.words
            && *made_by == key
        {
            return StreamBytes::Kept(Arc::clone(words));
        }
        let words = make();
        self.streams.keep_words(at, kept, key, &words);
        StreamBytes::Kept(words)
    }

    /// The least and greatest index of a draw's index bytes: kept with kept bytes, found now
    /// for read ones.
    pub(in crate::services::renderer) fn index_ends(
        &mut self,
        (at, bytes): (Range, &StreamBytes),
        kind: vk::IndexType,
    ) -> Option<(u32, u32)> {
        let find = |bytes: &[u8]| spent(Span::IndexRange, || index_range(bytes, kind));
        let kept = match bytes {
            StreamBytes::Read(read) => return find(read),
            StreamBytes::Kept(kept) => kept,
        };
        let Some(held) = self.streams.holding(at, kept) else {
            return find(kept);
        };
        if let Some((found_as, ends)) = held.derived.ends
            && found_as == kind
        {
            return ends;
        }
        let ends = find(kept);
        held.derived.ends = Some((kind, ends));
        ends
    }

    /// The least and greatest index of the kept index bytes of exactly `at`, when they are
    /// kept: what the draw's indices give if the watch says they are unchanged (cut 1's first
    /// pass, which reads nothing of the range).
    pub(in crate::services::renderer) fn kept_index_ends(
        &mut self,
        at: Range,
        kind: vk::IndexType,
    ) -> Option<Option<(u32, u32)>> {
        let kept = self.streams.kept(at)?;
        Some(self.index_ends((at, &StreamBytes::Kept(kept)), kind))
    }
}
