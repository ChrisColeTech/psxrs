//! Validate the final lane places, after planning, before the first descriptor write.

use super::super::LaneRange;
use super::{Error, LaneDispatch, Place, vk};
use std::fmt::Write;

const BINDINGS: usize = 12;

/// An aligned-down descriptor must also shift the module's first byte.
pub(super) fn prefix(
    range: &LaneRange,
    before: u64,
    words: Option<&mut [u32]>,
) -> Result<(), Error> {
    let invalid = || {
        Error::Request(format!(
            "lane binding {} guest {:#x} missing offset word for prefix {before}",
            range.binding, range.address
        ))
    };
    let (word, step) = range.before.ok_or_else(invalid)?;
    let slot = words
        .and_then(|it| it.get_mut(word as usize))
        .ok_or_else(invalid)?;
    if step == 0 || !before.is_multiple_of(step) {
        return Err(invalid());
    }
    *slot = u32::try_from(before).map_err(|_| invalid())?;
    Ok(())
}

pub(super) fn check(
    ranges: &[LaneRange],
    places: &[Place],
    scratch: u64,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<(), Error> {
    if ranges.len() != places.len() {
        return Err(Error::Request(format!(
            "lane dispatch has {} bindings but {} places",
            ranges.len(),
            places.len()
        )));
    }
    for (range, place) in ranges.iter().zip(places) {
        let invalid = |why: &str| {
            Error::Request(format!(
                "lane binding {} guest {:#x}+{}: {why}",
                range.binding, range.address, range.bytes
            ))
        };
        let read = range.padded.unwrap_or(0).max(range.bytes);
        if range.address.checked_add(read).is_none() {
            return Err(invalid("read span wraps"));
        }
        let (offset, size) = match *place {
            Place::Direct {
                offset,
                size,
                before,
                ..
            } => {
                if size.checked_sub(before).is_none_or(|n| n < range.bytes)
                    || (range.padded.is_some() && !size.is_multiple_of(4))
                {
                    return Err(invalid("short direct range after alignment prefix"));
                }
                (offset, size)
            }
            Place::Copied {
                slot, size, filled, ..
            }
            | Place::Kept { slot, size, filled } => {
                if slot.checked_add(size).is_none_or(|end| end > scratch) || size < read {
                    return Err(invalid("scratch slot outside allocation"));
                }
                if (filled && (!slot.is_multiple_of(4) || !size.is_multiple_of(4)))
                    || (!filled && read > range.bytes)
                {
                    return Err(invalid("missing or misaligned scratch padding"));
                }
                if let Place::Copied { spans, .. } = place {
                    // Planning and placement query the mapping separately. A miss in
                    // copied_place becomes an empty vec, not a valid nonempty copy.
                    let total = spans.iter().try_fold(0u64, |sum, &(_, start, bytes)| {
                        start.checked_add(bytes)?;
                        (bytes != 0).then_some(())?;
                        sum.checked_add(bytes)
                    });
                    if total != Some(range.bytes) {
                        return Err(invalid("copy spans do not cover the logical bytes"));
                    }
                } else if range.stored {
                    return Err(invalid("kept read-only slot used for a store"));
                }
                (slot, if filled { size } else { range.bytes })
            }
        };
        if !offset.is_multiple_of(limits.min_storage_buffer_offset_alignment)
            || offset.checked_add(size).is_none()
            || size == 0
            || size > u64::from(limits.max_storage_buffer_range)
        {
            return Err(invalid(&format!(
                "invalid descriptor offset {offset} size {size}"
            )));
        }
    }
    Ok(())
}

/// Planned guest coverage, not a statement that the shader accessed every byte.
pub(super) fn describe(
    run: &LaneDispatch<'_>,
    places: &[Place],
    opened: u64,
    scratch: vk::Buffer,
) -> String {
    let n = run.ranges.len();
    let mut out = format!(
        "key {:016x} groups {:?} run {opened} bindings {}/{} scratch {scratch:?}",
        run.key,
        run.groups,
        n.min(BINDINGS),
        n
    );
    for (range, place) in run.ranges.iter().zip(places).take(BINDINGS) {
        let read = range.padded.unwrap_or(0).max(range.bytes);
        let write = if range.stored { range.bytes } else { 0 };
        let _ = write!(
            out,
            "\n      b{} guest {:#x} logical {} read {read} store {write}",
            range.binding, range.address, range.bytes
        );
        match place {
            Place::Direct {
                buffer,
                offset,
                size,
                before,
            } => {
                let _ = write!(out, " direct {buffer:?}+{offset}:{size} prefix {before}");
            }
            Place::Copied {
                spans,
                slot,
                size,
                filled,
            } => {
                let _ = write!(
                    out,
                    " copy {slot}:{size} spans {} filled {filled}",
                    spans.len()
                );
            }
            Place::Kept { slot, size, filled } => {
                let _ = write!(out, " kept {slot}:{size} filled {filled}");
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/lane_coverage.rs"]
mod tests;
