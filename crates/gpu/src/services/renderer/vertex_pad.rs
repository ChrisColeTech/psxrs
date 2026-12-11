//! A stream copy padded with zero records, for a device without `robustBufferAccess2`
//! (MoltenVK, docs/waves/M7.md §12.4): a fetch past the V#'s records reads 0 on the console in
//! every channel, so the bound copy goes on, zero-filled, to the furthest record the draw
//! fetches, and the device reads those zeros inside its buffer instead of past it.
//! reference-matched: as `vertex_range.rs` (PS4Recomp `resource_patching_pass.cpp:459-467`, 0
//! is read past `stride * records`).

use super::super::pool::Pool;
use super::super::request::StreamBytes;
use super::{Fetch, Reach};
use crate::services::renderer::formats::element;

impl Reach {
    /// The bytes, from the copy's start, that cover every record the draw fetches through
    /// `fetch`; `None` when a fetch is before the copy's first record (a negative index), which
    /// padding after it can't hold.
    pub fn padded(&self, fetch: Fetch) -> Option<u64> {
        let stride = u64::from(fetch.view.stride);
        let widest = u64::from(fetch.offset) + element(fetch.view.data_format).0;
        if stride == 0 {
            return Some(widest);
        }
        let reached = match fetch.per_instance {
            true => u64::from(self.instances.checked_sub(1)?),
            false => {
                let (least, most) = self.vertices?;
                let first = self.first_vertex();
                (least >= 0).then_some(most.cast_unsigned().checked_sub(first)?)?
            }
        };
        Some(reached * stride + widest.max(1).next_multiple_of(stride))
    }
}

/// `bytes`, followed by zeros up to `total` bytes (a copy from the pool; the read goes back).
pub(in crate::services::renderer) fn pad(
    pool: &mut Pool,
    bytes: StreamBytes,
    total: u64,
) -> StreamBytes {
    let length = bytes.len();
    let total = usize::try_from(total).unwrap_or(length).max(length);
    let mut padded = pool.take(total);
    padded[..length].copy_from_slice(&bytes);
    padded[length..].fill(0);
    pool.keep_stream_bytes(bytes);
    StreamBytes::Read(padded)
}
