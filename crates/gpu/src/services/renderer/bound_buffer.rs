//! A stage's copied storage buffer (`bound.rs`, docs/waves/FLWIN-DRAW.md D1): a buffer the
//! program only reads, small enough to copy on a card with memory of its own. Its bytes come
//! through the write watch as a vertex stream's do (`kept_streams::watched_range`): when the
//! watch says its range is unchanged since its kept bytes were read, the draw shares those
//! bytes with no read and no copy; any other answer reads (only the pages written since, when
//! bytes are kept), compares and keeps. The watch sees device writes too, so a range a dispatch
//! wrote is read again.

use os::GuestAccess;

use super::pool::{Pool, watched_range};
use super::request::StreamBytes;
use crate::model::Error;
use crate::model::descriptors::BufferView;
use crate::services::measured::Kind;
use crate::services::watch_check::{self, Watching};

/// Whether a copied buffer of `count` bytes is read through the write watch: whole dwords, at
/// least one. Any other length is padded to whole dwords with zeros, so it is read each time.
pub(super) fn watched(count: u64) -> bool {
    count >= 4 && count.is_multiple_of(4)
}

/// The bytes of the buffer `view` describes, bound at `binding`, for this draw.
pub(super) fn copied(
    view: &BufferView,
    binding: u32,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
) -> Result<StreamBytes, Error> {
    let (address, count) = (view.address, view.bytes());
    let named = |error| match error {
        Error::Guest(why) => Error::Guest(format!("{why}; binding {binding}, V# {view:?}")),
        other => other,
    };
    if watched(count) {
        let reading = (watch_check::checking(), (Kind::Buffers, Watching::Buffers));
        return watched_range((memory, pool), (address, count), reading).map_err(named);
    }
    let mut bytes = match pool.read_this_draw(address, count) {
        Some(bytes) => bytes,
        None => {
            let read = super::bindings::read(Kind::Buffers, (memory, pool), address, count);
            let bytes = read.map_err(named)?;
            pool.read_in_this_draw(address, &bytes);
            bytes
        }
    };
    // The program reads whole dwords, and a buffer needs at least one.
    bytes.resize(bytes.len().next_multiple_of(4).max(4), 0);
    Ok(StreamBytes::Read(bytes))
}

#[cfg(test)]
#[path = "tests/bound_buffer.rs"]
mod tests;
