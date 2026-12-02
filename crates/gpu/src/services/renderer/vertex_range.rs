//! Which of a V#'s records a PS4 draw reads, so that only those are copied (docs/waves/READS.md,
//! W-STREAMS). A fetch reads record `index` of its V#, and one at or past the V#'s records reads
//! 0 on the console, in every channel. The copy starts at the draw's least vertex record and
//! keeps the stride, so every read inside the V# reads the same bytes as a whole copy would,
//! and every read outside it is still outside the bound range.
//! reference-matched: PS4Recomp `3rdparty/gcn-recompiler/src/shader_recompiler/ir/passes/
//! resource_patching_pass.cpp:310-317, 425-428, 459-467` (the range is `stride * records`
//! bytes, `records` bytes with stride 0, and 0 is read past it); AnyPS5
//! `docs/dev/debt/libSceAgcDriver.md:389` (W reads 0 too, measured on RDNA2).

use ash::vk;

use super::attributes;
use super::formats::element;
use crate::model::Error;
use crate::model::descriptors::BufferView;
use crate::services::measured::{Span, spent};

/// The vertex and instance indices a draw fetches with, before any V# limits them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Reach {
    /// The least and greatest vertex record, in 64 bits so that nothing wraps; `None` when the
    /// draw has no vertices.
    vertices: Option<(i64, i64)>,
    instances: u32,
}

/// What one stream copies: `length` bytes from `start` bytes past the V#'s address. `outside`
/// says that some fetch reads past the V#'s records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Copied {
    pub start: u64,
    pub length: u64,
    pub outside: bool,
}

/// One stream's V#, its attribute's byte offset in each record, and its index.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fetch<'a> {
    view: &'a BufferView,
    offset: u32,
    per_instance: bool,
}

impl<'a> Fetch<'a> {
    pub fn new(view: &'a BufferView, offset: u32, per_instance: bool) -> Self {
        Self {
            view,
            offset,
            per_instance,
        }
    }
}

impl Reach {
    /// `copied`, or the refusal by name of a fetch past the V#'s records on a device that is not
    /// `robust` (`Supported::robust_buffers`), where its read would be undefined.
    pub fn checked(&self, fetch: Fetch, robust: bool) -> Result<Copied, Error> {
        let copied = self.copied(fetch);
        let view = fetch.view;
        let past = format!(
            "a vertex fetch past the {} records of the V# at {:#x}",
            view.records, view.address
        );
        if copied.outside && !robust {
            let why = format!("{past}, on a device without robustBufferAccess2");
            return Err(Error::Unsupported(why));
        }
        // An integer stream is given to the device as four words (`attributes`).
        let channels = match attributes::integers(view) {
            Some(_) => 4,
            None => element(view.data_format).1,
        };
        // Past its records the console reads 0 in every channel, and the device fills a
        // missing w with 1 (measured: tests/device_streams.rs).
        if copied.outside && channels < 4 {
            let why = format!("{past}, of {channels} channels: the device would read w as 1");
            return Err(Error::Unsupported(why));
        }
        Ok(copied)
    }

    /// The draw's vertex offset for streams that start at `first_vertex()`: each index keeps
    /// its record. One that doesn't fit in 32 bits is refused by name.
    pub fn lowered(&self, offset: i32) -> Result<i32, Error> {
        let first = self.first_vertex();
        let lowered = i64::from(offset) - i64::try_from(first).unwrap_or(i64::MAX);
        i32::try_from(lowered).map_err(|_| {
            let what = format!("a vertex offset of {offset} with streams from record {first}");
            Error::Unsupported(what)
        })
    }

    /// From the draw's index bytes (each index counts, since psxrs never restarts a
    /// primitive), or `count` generated indices; `offset` is the fetch shader's vertex offset.
    pub fn new(
        indices: Option<&(Vec<u8>, vk::IndexType)>,
        count: u32,
        offset: i32,
        instances: u32,
    ) -> Self {
        let ends = match indices {
            Some((bytes, kind)) => {
                let size = if *kind == vk::IndexType::UINT32 { 4 } else { 2 };
                let value = |index: &[u8]| {
                    let place = index.iter().rev();
                    place.fold(0u32, |value, byte| value << 8 | u32::from(*byte))
                };
                let values = || bytes.chunks_exact(size).map(value);
                spent(Span::IndexRange, || values().min().zip(values().max()))
            }
            None => count.checked_sub(1).map(|last| (0, last)),
        };
        let add = |index: u32| i64::from(index) + i64::from(offset);
        Self {
            vertices: ends.map(|(least, most)| (add(least), add(most))),
            instances,
        }
    }

    /// The first record that every per-vertex stream's copy starts at; the draw's vertex offset
    /// is lowered by it.
    pub fn first_vertex(&self) -> u64 {
        self.vertices
            .map_or(0, |(least, _)| least.max(0).cast_unsigned())
    }

    /// The bytes of `fetch`'s V# that the draw reads.
    pub fn copied(&self, fetch: Fetch) -> Copied {
        let Fetch {
            view,
            offset,
            per_instance,
        } = fetch;
        let (stride, records) = (u64::from(view.stride), i64::from(view.records));
        let widest = u64::from(offset) + element(view.data_format).0;
        if stride == 0 {
            // Every fetch reads the same bytes, checked as bytes.
            let outside = widest > view.bytes();
            return Copied {
                start: 0,
                length: view.bytes(),
                outside: outside && self.reads_any(per_instance),
            };
        }
        let ends = match per_instance {
            true => self
                .instances
                .checked_sub(1)
                .map(|last| (0, i64::from(last))),
            false => self.vertices,
        };
        let Some((least, most)) = ends else {
            return Copied {
                start: 0,
                length: 0,
                outside: false,
            };
        };
        let outside = least < 0 || most >= records;
        let first = match per_instance {
            true => 0,
            false => self.first_vertex(),
        };
        let last = most.min(records - 1);
        if last < 0 || first.cast_signed() > last {
            return Copied {
                start: 0,
                length: 0,
                outside,
            };
        }
        let last = last.cast_unsigned();
        let start = first * stride;
        // Up to the last used record's attribute in whole strides, never past the V#: records
        // past the last used one are reached only by indices outside the V#.
        let used = (last - first) * stride + widest.max(1).next_multiple_of(stride);
        Copied {
            start,
            length: used.min(view.bytes() - start),
            outside,
        }
    }

    fn reads_any(&self, per_instance: bool) -> bool {
        match per_instance {
            true => self.instances > 0,
            false => self.vertices.is_some(),
        }
    }
}

#[cfg(test)]
#[path = "tests/vertex_range.rs"]
mod tests;
