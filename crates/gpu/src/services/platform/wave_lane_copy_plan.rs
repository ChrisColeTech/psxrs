//! Which of a lane dispatch's ranges the device copies into scratch slots
//! (`wave_lane_places.rs`), and why a card with memory of its own copies the small ones.
//!
//! Such a card reaches imported host memory across the bus, access by access. Measured on an
//! RTX 5090 with First Light's skinning dispatch (program 929b8015, 198 groups, seven read
//! ranges of about 100 KiB and three stored ones of 152 KiB): 15.7 ms bound in place, 13.4 ms
//! with the read ranges copied, 0.2 ms with the stored ones copied too
//! (docs/waves/FLWIN.md C1). The copies are the device's own commands, in the queue's order
//! around the dispatch: in before it, the stored ones back after it.
//!
//! A stored range goes back whole, as the runner already wrote back a stored range it could
//! not bind in place (docs/waves/FLWIN.md names the reference that does the same). What
//! that can lose is a guest write, between the two copies, to bytes of the range the module
//! did not store; the ranges are held small, and one that another range of the dispatch
//! overlaps stays in place, as does every range on a device that shares the host's memory.

use super::LaneRange;
use super::places::slot_bytes;

/// Whether two ranges are the same bytes: a module binding one buffer twice, read and stored
/// (First Light's cutscene skinning, FLWIN-SPEED item 5). Copied, both bind one slot
/// (`places`), so they alias on the device as they do in place.
pub(super) fn same_range(left: &LaneRange, right: &LaneRange) -> bool {
    (left.address, left.bytes, left.padded) == (right.address, right.bytes, right.padded)
}

/// Whether two ranges share bytes that one of them stores, when one of them is `copied`; the
/// same range twice does not (`same_range`).
pub(super) fn copied_alias(left: &LaneRange, right: &LaneRange, copied: bool) -> bool {
    let empty = left.bytes == 0 || right.bytes == 0;
    if !copied || !(left.stored || right.stored) || empty || same_range(left, right) {
        return false;
    }
    match (
        left.address.checked_add(left.bytes),
        right.address.checked_add(right.bytes),
    ) {
        (Some(left_end), Some(right_end)) => left.address < right_end && right.address < left_end,
        _ => true,
    }
}

/// The most bytes of one range, and of all of one dispatch's ranges, copied by choice. First
/// Light's tiled lighting dispatch stores one range of 6.25 MiB (7 ms a dispatch in place).
pub(super) const COPY_MOST: u64 = 8 << 20;
pub(super) const COPIES_MOST: u64 = 32 << 20;

/// **Diagnostic, never for play.** `PSXRS_DIAG_LANE_IN_PLACE=1` copies nothing by choice, so
/// a picture or a time can be compared with every range that fits bound in place.
pub(super) fn in_place_asked() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_LANE_IN_PLACE").is_ok_and(|it| it == "1"))
}

/// The most bytes of a stored range copied by choice for each group the dispatch runs: a
/// stored range goes back whole, so a dispatch of a few groups that stores a few bytes of a
/// large range binds it in place. First Light's one-group dispatches over a 1 MiB stored range
/// spent about 0.1 ms each on the two copies (docs/waves/FLWIN.md C7); its skinning dispatch
/// (198 groups, 152 KiB stored) is still copied.
pub(super) const STORED_COPY_PER_GROUP: u64 = 64 << 10;

/// `copy_plan` for a dispatch of any size.
#[cfg(test)]
pub(super) fn copy_plan(ranges: &[LaneRange], fits: &[bool], local: bool) -> Vec<bool> {
    copy_plan_for(ranges, fits, local, u64::MAX)
}

/// Which ranges are copied: each one that does not fit in place (`fits`), and, on a card with
/// memory of its own (`local`), each one that shares no bytes with a range of the dispatch
/// where either is stored, while it and the dispatch's share stay small, and a stored one is
/// small for the dispatch's `groups` (`STORED_COPY_PER_GROUP`).
pub(super) fn copy_plan_for(
    ranges: &[LaneRange],
    fits: &[bool],
    local: bool,
    groups: u64,
) -> Vec<bool> {
    let mut room = COPIES_MOST;
    let mut copied = Vec::with_capacity(ranges.len());
    for (index, (range, fits)) in ranges.iter().zip(fits).enumerate() {
        // The same range again shares the first one's slot, so it is placed as the first.
        if let Some(first) = ranges[..index].iter().position(|it| same_range(it, range)) {
            copied.push(copied[first] || !*fits);
            continue;
        }
        let others = ranges.iter().enumerate().filter(|(at, _)| *at != index);
        let mut aliases = others.map(|(_, other)| copied_alias(range, other, true));
        let bytes = slot_bytes(range);
        let stored = (ranges.iter()).any(|it| it.stored && same_range(it, range));
        let worth = !stored || bytes <= groups.saturating_mul(STORED_COPY_PER_GROUP);
        let chosen = local && worth && !aliases.any(|it| it) && bytes <= COPY_MOST.min(room);
        if *fits && chosen {
            room -= bytes;
        }
        copied.push(!*fits || chosen);
    }
    copied
}

#[cfg(test)]
#[path = "tests/lane_copy_plan.rs"]
mod tests;
