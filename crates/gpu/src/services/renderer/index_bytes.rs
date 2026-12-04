//! A draw's index bytes (S7c-4): through the write watch as a vertex stream's are, so an
//! unchanged index range is the kept bytes with no read, and its least and greatest index are
//! kept with them (`kept_derived.rs`). Every other answer reads, compares and counts as before.

use ash::vk;
use os::GuestAccess;

use super::super::pool::{Pool, watched_range};
use super::super::request::StreamBytes;
use crate::model::{Draw, Error, Indices};
use crate::services::measured::Kind;
use crate::services::watch_check::{self, Watching};

/// A draw's index bytes and width, if any, and its least and greatest vertex index.
pub(in crate::services::renderer) type DrawIndices =
    (Option<(StreamBytes, vk::IndexType)>, Option<(u32, u32)>);

/// The index bytes, with their ends; a draw without an index buffer draws 0 to count - 1.
pub(in crate::services::renderer) fn indices(
    draw: &Draw,
    memory: &dyn GuestAccess,
    pool: &mut Pool,
) -> Result<DrawIndices, Error> {
    let Indices::Buffer {
        address,
        wide,
        first,
    } = draw.indices
    else {
        return Ok((None, draw.count.checked_sub(1).map(|last| (0, last))));
    };
    let (size, kind) = match wide {
        true => (4, vk::IndexType::UINT32),
        false => (2, vk::IndexType::UINT16),
    };
    let at = (
        address + u64::from(first) * size,
        u64::from(draw.count) * size,
    );
    let which = (watch_check::checking(), (Kind::Indices, Watching::Indices));
    let bytes = watched_range((memory, pool), at, which)?;
    let ends = pool.index_ends((at, &bytes), kind);
    Ok((Some((bytes, kind)), ends))
}
