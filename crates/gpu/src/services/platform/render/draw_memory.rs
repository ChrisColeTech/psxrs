//! The buffers that draws put their data in. Each place is used once, until `restart`, which
//! is called only when every draw since the last one has finished. They grow in chunks, and
//! are kept up to `KEPT_DRAW_BYTES`: a batch the size of the last one makes no new buffer.
//! Making and freeing one each batch cost about 1 s in 10 in a title's battle (run 48).

use std::sync::Arc;

use ash::vk;

use crate::constants::overlap::{DRAW_LIMIT, MAX_DRAW_BYTES, SLOTS};
use crate::constants::{DRAW_CHUNK_BYTES, FULL_DRAW_BYTES, KEPT_DRAW_BYTES};
use crate::model::Error;
use crate::services::draw_buffers;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::Context;
use crate::services::platform::resources::HostBuffer;
use crate::services::renderer::request::{Bound, DrawRequest, StreamBytes};

/// The least each place is aligned to.
const LEAST_ALIGNMENT: u64 = 16;

/// What a draw buffer is used as: a draw's storage, constants, vertices and indices.
pub(in crate::services::platform) const DRAW_USAGE: vk::BufferUsageFlags =
    vk::BufferUsageFlags::from_raw(
        vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
            | vk::BufferUsageFlags::UNIFORM_BUFFER.as_raw()
            | vk::BufferUsageFlags::VERTEX_BUFFER.as_raw()
            | vk::BufferUsageFlags::INDEX_BUFFER.as_raw(),
    );

/// Where some of a draw's bytes are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Place {
    pub buffer: vk::Buffer,
    pub offset: u64,
    pub size: u64,
}

pub(super) struct DrawMemory {
    /// Full ones first, then the one in use, then ones that aren't in use yet.
    buffers: Vec<HostBuffer>,
    current: usize,
    /// How much of the current one is used.
    used: u64,
    alignment: u64,
    context: Arc<Context>,
    /// How many buffers it has made.
    #[cfg(test)]
    pub made: usize,
}

/// The lengths of everything the draw puts in its buffer.
pub(super) fn lengths(request: &DrawRequest) -> impl Iterator<Item = usize> {
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    let bound = stages.into_iter().flatten().flat_map(|stage| &stage.bound);
    let bound = bound.filter_map(|(_, bound)| match bound {
        // Kept storage bytes are bound from the device's copy (`sets.rs`), like kept streams.
        Bound::Storage(StreamBytes::Read(bytes)) => Some(bytes.len()),
        Bound::Storage(StreamBytes::Kept(_)) => None,
        Bound::Words(bytes) => Some(bytes.len()),
        Bound::Guest(..) | Bound::Gds(_) => None,
        Bound::Texture(_)
        | Bound::Target(..)
        | Bound::Stored(..)
        | Bound::StorageImage(_)
        | Bound::Sampler(_)
        | Bound::Table(_) => None,
    });
    // A kept stream's bytes are bound from the device's copy of them (`stream_buffers.rs`).
    let streams = request
        .streams
        .iter()
        .filter_map(|stream| match &stream.bytes {
            StreamBytes::Read(bytes) => Some(bytes.len()),
            StreamBytes::Kept(_) => None,
        });
    // Kept index bytes are put in draw memory too (`objects.rs`), so they count either way.
    let indices = request.indices.iter().map(|(bytes, _)| bytes.len());
    bound.chain(streams).chain(indices)
}

impl DrawMemory {
    pub fn create(context: &Arc<Context>) -> Self {
        let limits = &context.properties.limits;
        let storage = limits.min_storage_buffer_offset_alignment;
        let uniform = limits.min_uniform_buffer_offset_alignment;
        Self {
            buffers: Vec::new(),
            current: 0,
            used: 0,
            alignment: storage.max(uniform).max(LEAST_ALIGNMENT),
            context: Arc::clone(context),
            #[cfg(test)]
            made: 0,
        }
    }

    /// Whether the draws since `restart` have taken `FULL_DRAW_BYTES` of buffers: the ones
    /// they passed over, and the one in use once it holds anything. A draw of at most a chunk
    /// then needs at most one buffer more, of one chunk, so a batch that ends here needs no
    /// more than `KEPT_DRAW_BYTES`.
    pub fn is_full(&self) -> bool {
        let in_use = usize::from(self.used > 0);
        let taken = self.buffers.iter().take(self.current + in_use);
        taken.map(|held| held.size).sum::<u64>() >= FULL_DRAW_BYTES
    }

    /// The room `length` bytes take: no place is empty, and the next one is aligned.
    fn room(&self, length: usize) -> u64 {
        (length as u64).max(1).next_multiple_of(self.alignment)
    }

    /// Starts a draw whose data has these lengths: it goes after every earlier draw's, in one
    /// buffer. Answers how many bytes it takes.
    pub fn begin(&mut self, mut lengths: impl Iterator<Item = usize>) -> Result<u64, Error> {
        let wanted = lengths
            .try_fold(0u64, |sum, length| sum.checked_add(self.room(length)))
            .filter(|wanted| *wanted <= crate::constants::BATCH_BYTES)
            .ok_or_else(|| Error::Unsupported(DRAW_LIMIT.into()))?;
        while let Some(held) = self.buffers.get(self.current) {
            if self.used + wanted <= held.size {
                return Ok(wanted);
            }
            self.current += 1;
            self.used = 0;
        }
        let size = wanted.next_power_of_two().max(DRAW_CHUNK_BYTES);
        let allocated: u64 = self.buffers.iter().map(|held| held.size).sum();
        if allocated.saturating_add(size) > MAX_DRAW_BYTES / SLOTS as u64 {
            return Err(Error::Unsupported(DRAW_LIMIT.into()));
        }
        let made = draw_buffers::made(size, || HostBuffer::create(&self.context, size, DRAW_USAGE));
        self.buffers.push(made?);
        #[cfg(test)]
        {
            self.made += 1;
        }
        Ok(wanted)
    }

    /// Puts `bytes` at the draw's next place.
    pub fn put(&mut self, bytes: &[u8]) -> Result<Place, Error> {
        timed(Phase::Buffers, || {
            let (offset, room) = (self.used, self.room(bytes.len()));
            let held = self.buffers.get_mut(self.current);
            let held = held.filter(|held| offset + room <= held.size);
            let held = held.ok_or_else(|| {
                let length = bytes.len();
                Error::Driver(format!("{length} bytes the draw did not count"))
            })?;
            let start = offset as usize;
            held.bytes_mut()[start..start + bytes.len()].copy_from_slice(bytes);
            self.used += room;
            Ok(Place {
                buffer: held.buffer,
                offset,
                size: (bytes.len() as u64).max(1),
            })
        })
    }

    /// Every place may be used again. **The caller has waited for each draw that used one.**
    /// The buffers stay, in their order, while they are no more than `KEPT_DRAW_BYTES`; the
    /// last ones go first when they are more.
    pub fn restart(&mut self) {
        (self.current, self.used) = (0, 0);
        let mut bytes: u64 = self.buffers.iter().map(|held| held.size).sum();
        while bytes > KEPT_DRAW_BYTES
            && let Some(held) = self.buffers.pop()
        {
            bytes -= held.size;
            draw_buffers::freed(held.size, held);
        }
    }
}

#[cfg(test)]
#[path = "tests/draw_memory.rs"]
mod tests;
