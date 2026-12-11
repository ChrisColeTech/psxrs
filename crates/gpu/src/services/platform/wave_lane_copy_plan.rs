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
//! not bind in place. reference-matched: rpcsx writes a buffer the GPU wrote back over its
//! whole address range (`rpcsx/gpu/Cache.cpp:718-730`, `739-754`). What that can lose is a
//! guest write, between the two copies, to bytes of the range the module did not store; the
//! ranges are held small, and one that another range of the dispatch overlaps stays in
//! place, as does every range on a device that shares the host's memory.

use super::LaneRange;
use super::places::{copied_alias, slot_bytes};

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

/// Which ranges are copied: each one that does not fit in place (`fits`), and, on a card with
/// memory of its own (`local`), each one that shares no bytes with a range of the dispatch
/// where either is stored, while it and the dispatch's share stay small.
pub(super) fn copy_plan(ranges: &[LaneRange], fits: &[bool], local: bool) -> Vec<bool> {
    let mut room = COPIES_MOST;
    let mut copied = Vec::with_capacity(ranges.len());
    for (index, (range, fits)) in ranges.iter().zip(fits).enumerate() {
        let others = ranges.iter().enumerate().filter(|(at, _)| *at != index);
        let mut aliases = others.map(|(_, other)| copied_alias(range, other, true));
        let bytes = slot_bytes(range);
        let chosen = local && !aliases.any(|it| it) && bytes <= COPY_MOST.min(room);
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
