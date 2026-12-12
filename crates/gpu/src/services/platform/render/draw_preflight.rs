//! Final PS4 draw inputs, before allocating or updating any descriptor.

use ash::vk;

use crate::model::Error;
use crate::services::renderer::request::{Bound, DrawRequest};

pub(super) fn check(draw: &DrawRequest, limits: &vk::PhysicalDeviceLimits) -> Result<(), Error> {
    if let Some((bytes, kind)) = &draw.indices {
        let width = match *kind {
            vk::IndexType::UINT16 => 2,
            vk::IndexType::UINT32 => 4,
            _ => return Err(Error::Request(format!("PS4 index type {kind:?}"))),
        };
        // cmd_bind_index_buffer has no slice length: a short copy can read the next draw.
        let needed = u64::from(draw.count) * width;
        if needed > bytes.len() as u64 {
            return Err(Error::Request(format!(
                "draw at index offset 0: {} {kind:?} indices need {needed} bytes, have {}",
                draw.count,
                bytes.len()
            )));
        }
    }
    let max = u64::from(limits.max_storage_buffer_range);
    let alignment = limits.min_storage_buffer_offset_alignment;
    for (set, stage) in std::iter::once(&draw.vertex).chain(&draw.pixel).enumerate() {
        for (binding, bound) in &stage.bound {
            // A read-only V# can fall back to a copy. A stored one must bind in place.
            // A covering import shifts the base by whole import alignment units.
            let valid = match bound {
                Bound::Guest(r) => {
                    (1..=max).contains(&r.bytes)
                        && r.stored.is_none_or(|at| at == r.address)
                        && r.address.checked_add(r.bytes).is_some()
                        && r.base != 0
                        && (r.base as u64).checked_add(r.import).is_some()
                        && r.offset.is_multiple_of(alignment)
                        && r.offset
                            .checked_add(r.bytes)
                            .is_some_and(|end| end <= r.import)
                }
                Bound::Storage(bytes) => (1..=max).contains(&(bytes.len() as u64)),
                _ => true,
            };
            if !valid {
                let span = match bound {
                    Bound::Guest(r) => format!("{r:?}"),
                    _ => format!(
                        "copy of {} bytes",
                        bound.buffer_bytes().map_or(0, <[u8]>::len)
                    ),
                };
                return Err(Error::Request(format!(
                    "PS4 storage set {set} binding {binding}: {span}; nonempty range required, \
                     max {max}, offset alignment {alignment}, store must name the bound range"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/draw_preflight.rs"]
mod tests;
