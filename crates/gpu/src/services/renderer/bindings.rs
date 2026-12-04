//! What a draw reads besides its registers: vertex streams by the fetch shader's table, the
//! index buffer, and each stage's bindings (`bound`).

use ash::vk;
use os::GuestAccess;

pub(super) use super::bound::bound;
use super::pool::{Pool, watched_stream};
use super::read_plan::Cursor;
use super::request::{StreamBytes, VertexStream};
use super::stages::{self, Stage};
use super::vertex_range::{Fetch, Reach};
use super::{attributes, formats};
use crate::model::descriptors::BufferView;
use crate::model::{Draw, Error, Indices};
use crate::services::measured::{self, Kind, Span, spent};
use crate::services::watch_check;

pub(super) fn fixed<const N: usize>(words: &[u32]) -> [u32; N] {
    let mut fixed = [0; N];
    for (slot, word) in fixed.iter_mut().zip(words) {
        *slot = *word;
    }
    fixed
}

/// `stages::read`, measured as `kind`, into a buffer from the pool.
pub(super) fn read(
    kind: Kind,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    address: u64,
    count: u64,
) -> Result<Vec<u8>, Error> {
    measured::read(kind, address, count, || {
        stages::read_into(memory, address, count, &mut |length| pool.take(length))
    })
}

/// One stream per vertex input the module declares, read as the fetch shader reads it: only the
/// records `reach` says the draw uses (`vertex_range`). A per-vertex stream starts at
/// `reach.first_vertex()`. A fetch past a V#'s records reads 0 only on a `robust` device; on any
/// other, its draw is refused by name.
pub(super) fn streams(
    vertex: &Stage,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    reach: &Reach,
    robust: bool,
) -> Result<Vec<VertexStream>, Error> {
    pool.described(
        &vertex.module.stream_reads,
        &vertex.user_data,
        memory,
        |words, pool| {
            pool.all(
                |pool, streams| {
                    add_streams(vertex, (memory, pool), (reach, robust), streams, words)
                },
                Pool::keep_streams,
            )
        },
    )
}

/// A range that this draw read for a stream whose bytes are still as read: its address, its
/// length, and the stream's place.
pub(super) type Raw = (u64, u64, usize);

/// The bytes at `address`: a copy of a stream that this draw already read exactly that range
/// for, or a read. On the console all of a draw's reads happen during it, with nothing ordered
/// between its bindings, so one read for each range is a picture the console allows. Only one
/// draw's streams are shared, and only a whole, equal range; any other range is read.
pub(super) fn stream_bytes(
    (raw, streams): (&[Raw], &[VertexStream]),
    reading: (&dyn GuestAccess, &mut Pool),
    address: u64,
    count: u64,
) -> Result<StreamBytes, Error> {
    let same = raw
        .iter()
        .find(|(at, length, _)| (*at, *length) == (address, count));
    match same.and_then(|(_, _, place)| streams.get(*place)) {
        Some(read) => match &read.bytes {
            StreamBytes::Kept(kept) => Ok(StreamBytes::Kept(kept.clone())),
            StreamBytes::Read(read) => {
                let mut bytes = reading.1.take(read.len());
                bytes.copy_from_slice(read);
                Ok(StreamBytes::Read(bytes))
            }
        },
        None => watched_stream(reading, (address, count), watch_check::checking()),
    }
}

fn add_streams(
    vertex: &Stage,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    (reach, robust): (&Reach, bool),
    streams: &mut Vec<VertexStream>,
    words: &mut Cursor<'_>,
) -> Result<(), Error> {
    let mut raw: Vec<Raw> = Vec::new();
    for input in &vertex.module.resources.vertex_inputs {
        let attribute = vertex
            .fetch
            .as_ref()
            .and_then(|fetch| fetch.attributes.get(usize::from(input.fetch_index)))
            .ok_or_else(|| Error::Request("a vertex input without a fetch entry".to_owned()))?;
        let view = BufferView::from_words(fixed(words.next()?));
        // The index register is the vertex index (v0) or an instance index.
        let per_instance = attribute.index_register != 0;
        let offset = u32::from(attribute.offset);
        let range = reach.checked(Fetch::new(&view, offset, per_instance), robust)?;
        let address = view.address + range.start;
        let mut stream = VertexStream {
            location: u32::from(input.location),
            format: vk::Format::R32G32B32A32_SFLOAT,
            stride: view.stride,
            offset: u32::from(attribute.offset),
            per_instance,
            bytes: stream_bytes((&raw, streams), (memory, pool), address, range.length)?,
        };
        // Pushed first, so that a refusal of its format still gives its buffer back.
        let format = match attributes::integers(&view) {
            Some(integers) => {
                let (stride, offset) = (stream.stride, stream.offset);
                let at = ((address, range.length), &stream.bytes);
                let words = spent(Span::StreamWords, || {
                    pool.stream_words(at, (integers, stride, offset))
                });
                let read = std::mem::replace(&mut stream.bytes, words);
                pool.keep_stream_bytes(read);
                stream.stride = stream.stride.min(1) * attributes::WORDS_STRIDE;
                stream.offset = 0;
                None
            }
            None => Some(view),
        };
        let place = streams.len();
        streams.push(stream);
        if let (Some(view), Some(stream)) = (format, streams.last_mut()) {
            // Its bytes are as read: a later stream of this draw may share them.
            raw.push((address, range.length, place));
            stream.format = formats::vertex(&view)?;
        }
    }
    Ok(())
}

/// The draw's index bytes, when it has an index buffer.
pub(super) fn indices(
    draw: &Draw,
    memory: &dyn GuestAccess,
    pool: &mut Pool,
) -> Result<Option<(Vec<u8>, vk::IndexType)>, Error> {
    let Indices::Buffer {
        address,
        wide,
        first,
    } = draw.indices
    else {
        return Ok(None);
    };
    let (size, kind) = match wide {
        true => (4, vk::IndexType::UINT32),
        false => (2, vk::IndexType::UINT16),
    };
    let start = address + u64::from(first) * size;
    let count = u64::from(draw.count) * size;
    let bytes = read(Kind::Indices, (memory, pool), start, count)?;
    Ok(Some((bytes, kind)))
}

/// The first vertex the fetch shader adds to every index, from its user-data register.
pub(super) fn vertex_offset(vertex: &Stage) -> Result<i32, Error> {
    let Some(fetch) = &vertex.fetch else {
        return Ok(0);
    };
    if let Some(register) = fetch.instance_offset_register {
        return Err(Error::Unsupported(format!(
            "a fetch shader with an instance offset in user SGPR s{register}"
        )));
    }
    let Some(register) = fetch.vertex_offset_register else {
        return Ok(0);
    };
    let word = vertex.user_data.get(usize::from(register)).copied();
    word.map(u32::cast_signed).ok_or_else(|| {
        Error::Request(format!(
            "the vertex offset in user SGPR s{register} is unset"
        ))
    })
}

#[cfg(test)]
#[path = "tests/once.rs"]
mod tests;
