//! Buffers that draws read guest memory into, used again once a draw is recorded: a read
//! for one draw would otherwise make and free its own memory each time. **Only the memory is
//! used again, never what it held:** a buffer has exactly the read's length, and the read
//! writes every byte of it before anyone sees it.

use std::collections::HashMap;

use os::watch::Stamp;

use super::read_plan::{Cursor, Plan, Scratch};
use super::request::{DrawRequest, StreamBytes, TextureBytes, VertexStream};
use crate::constants::{READ_POOL_BUFFERS, READ_POOL_BYTES, READ_POOL_SMALLEST};
use crate::model::Error;
use crate::services::measured::{Span, spent};

#[path = "kept_patch.rs"]
mod kept_patch;
pub(super) use kept_patch::patched;
#[path = "kept_streams.rs"]
mod kept_streams;
pub(super) use kept_streams::{watched_range, watched_stream};
#[path = "pool_bound.rs"]
mod bound_keep;
#[path = "pool_textures.rs"]
mod textures_cache;

#[derive(Default)]
pub(super) struct Pool {
    descriptors: Scratch,
    /// Kept buffers by size class (`class_of`): a take pops one from its class, with no search
    /// and no moving of the others (a map by exact capacity moved its nodes at every take).
    kept: Vec<Vec<Vec<u8>>>,
    /// How many buffers are kept, and their memory by capacity.
    count: usize,
    bytes: usize,
    /// Streams' bytes kept between draws for the write watch: not buffers to reuse, but kept
    /// here because a draw's reads get this pool and nothing else.
    pub(super) streams: kept_streams::KeptStreams,
    /// Copied storage buffers' bytes kept the same way (`bound_buffer.rs`), apart from the
    /// streams so neither pushes the other's ranges out.
    pub(super) buffers: kept_streams::KeptStreams,
    /// The buffers this draw has read so far, by place and length (S7c-2): a later binding of
    /// the same range **in the same draw** is these bytes, as one GPU draw reads them once.
    /// Emptied when each draw's reads begin, so nothing here outlives its draw.
    this_draw: Vec<(u64, u64, Vec<u8>)>,
    /// This draw's batched write-watch looks (S7c-1, cut 1).
    pub(super) looks: super::look_batch::LookBatch,
    /// What this draw's first pass worked out from its descriptors (cut 1).
    pub(super) draw_words: super::draw_words::DrawWords,
    /// Texture bytes read since the last guest store or submission boundary, by address and
    /// length: a repeat with no write since is the same bytes with no read and no compare
    /// (`texture_reads.rs`, `docs/waves/M7.md` §21). No entry crosses a store, a dispatch,
    /// a write-back, or a batch's end.
    textures: HashMap<(u64, u64), (TextureBytes, Option<Stamp>)>,
    /// The bytes those entries hold, so the cache stays inside `TEXTURE_READ_CACHE_BYTES`.
    texture_bytes: usize,
}

impl Pool {
    /// A draw's reads begin: buffers read, looks made and words read for an earlier draw are
    /// never used again.
    pub fn draw_begins(&mut self) {
        while let Some((_, _, bytes)) = self.this_draw.pop() {
            self.keep(bytes);
        }
        self.looks.begin();
        self.draw_words.clear();
    }

    /// The bytes of `count` at `address` when this draw already read exactly that range.
    pub fn read_this_draw(&mut self, address: u64, count: u64) -> Option<Vec<u8>> {
        let index = self
            .this_draw
            .iter()
            .position(|(at, length, _)| (*at, *length) == (address, count))?;
        let mut copy = self.take(count as usize);
        copy.copy_from_slice(&self.this_draw[index].2);
        Some(copy)
    }

    /// Remembers a buffer this draw read, for `read_this_draw`.
    pub fn read_in_this_draw(&mut self, address: u64, bytes: &[u8]) {
        let mut copy = self.take(bytes.len());
        copy.copy_from_slice(bytes);
        self.this_draw.push((address, bytes.len() as u64, copy));
    }
    pub fn described<T>(
        &mut self,
        plan: &Plan,
        user: &[u32],
        memory: &dyn os::GuestAccess,
        fill: impl FnOnce(&mut Cursor<'_>, &mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        // This draw's first pass read these words already: they are used, not read again.
        if let Some((index, mut scratch)) = self.draw_words.take(plan, user) {
            let result = fill(&mut scratch.cursor(), self);
            self.draw_words.give_back(index, scratch);
            return result;
        }
        let mut scratch = std::mem::take(&mut self.descriptors);
        let result = plan.with(&mut scratch, user, memory, |words| fill(words, self));
        self.descriptors = scratch;
        result
    }

    /// A buffer of exactly `length` bytes whose contents are not to be used: a kept one of its
    /// size class, or a new one with the class's whole capacity.
    pub fn take(&mut self, length: usize) -> Vec<u8> {
        spent(Span::PoolTakes, || self.taken(length))
    }

    fn taken(&mut self, length: usize) -> Vec<u8> {
        let class = class_of(length);
        let mut buffer = match self.kept.get_mut(class).and_then(Vec::pop) {
            Some(buffer) => {
                self.count -= 1;
                self.bytes -= buffer.capacity();
                buffer
            }
            None => Vec::with_capacity(1 << class),
        };
        // Shorter is cut, longer gets zeros only where it grows: the read overwrites both. A
        // kept buffer keeps its last length, at least half its class, so little is zeroed.
        buffer.resize(length, 0);
        buffer
    }

    /// Keeps the buffer for another read, while the kept ones stay within their limits. It
    /// joins the largest class whose every length it holds, so any buffer can be kept.
    pub fn keep(&mut self, buffer: Vec<u8>) {
        let room = READ_POOL_BYTES.saturating_sub(self.bytes);
        let capacity = buffer.capacity();
        let fits = capacity >= READ_POOL_SMALLEST && capacity <= room;
        if fits && self.count < READ_POOL_BUFFERS {
            let class = capacity.ilog2() as usize;
            if self.kept.len() <= class {
                self.kept.resize_with(class + 1, Vec::new);
            }
            self.count += 1;
            self.bytes += capacity;
            self.kept[class].push(buffer);
        }
    }

    /// The values that `fill` adds, or its error once the buffers of those it added are kept.
    pub fn all<T>(
        &mut self,
        fill: impl FnOnce(&mut Self, &mut Vec<T>) -> Result<(), Error>,
        keep: fn(&mut Self, Vec<T>),
    ) -> Result<Vec<T>, Error> {
        let mut values = Vec::new();
        match fill(self, &mut values) {
            Ok(()) => Ok(values),
            Err(error) => {
                keep(self, values);
                Err(error)
            }
        }
    }

    pub fn keep_streams(&mut self, streams: Vec<VertexStream>) {
        for stream in streams {
            self.keep_stream_bytes(stream.bytes);
        }
    }

    /// Keeps a stream's buffer when it was read into one; kept bytes are shared, not ours.
    pub fn keep_stream_bytes(&mut self, bytes: StreamBytes) {
        if let StreamBytes::Read(buffer) = bytes {
            self.keep(buffer);
        }
    }

    /// Keeps every buffer that a draw read into.
    pub fn keep_request(&mut self, request: DrawRequest) {
        let stages = [Some(request.vertex), request.pixel].into_iter().flatten();
        for stage in stages {
            self.keep_bound(stage.bound);
        }
        self.keep_streams(request.streams);
        if let Some((bytes, _)) = request.indices {
            self.keep_stream_bytes(bytes);
        }
    }
}

/// The size class of a buffer of `length` bytes: the power of two that holds it, at least
/// `READ_POOL_SMALLEST`.
fn class_of(length: usize) -> usize {
    length
        .max(READ_POOL_SMALLEST)
        .next_power_of_two()
        .trailing_zeros() as usize
}

#[cfg(test)]
#[path = "tests/pool.rs"]
mod tests;
