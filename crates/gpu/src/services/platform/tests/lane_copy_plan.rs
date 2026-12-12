//! Which of a lane dispatch's ranges the device copies into scratch slots
//! (`wave_lane_copy_plan.rs`).

use super::super::LaneRange;
use super::{COPIES_MOST, COPY_MOST, copy_plan, copy_plan_for};

fn range(address: u64, bytes: u64, stored: bool) -> LaneRange {
    LaneRange {
        binding: 0,
        address,
        bytes,
        stored,
        padded: None,
        before: None,
    }
}

/// The shape of First Light's skinning dispatch: three ranges read, one stored.
fn skinning() -> [LaneRange; 4] {
    [
        range(0x8_4815_1700, 0x6ff0, false),
        range(0x8_da38_5f10, 0x1_8bc0, false),
        range(0x8_da4a_ef00, 0xc5e0, false),
        range(0x8_6831_71ec, 0x2_51a0, true),
    ]
}

#[test]
fn a_card_with_its_own_memory_copies_small_ranges_read_or_stored() {
    assert_eq!(copy_plan(&skinning(), &[true; 4], true), [true; 4]);
}

#[test]
fn without_memory_of_its_own_only_what_does_not_fit_is_copied() {
    let ranges = skinning();
    assert_eq!(copy_plan(&ranges, &[true; 4], false), [false; 4]);
    let fits = [true, false, true, false];
    assert_eq!(copy_plan(&ranges, &fits, false), [false, true, false, true]);
}

#[test]
fn ranges_that_share_bytes_one_of_them_stores_stay_in_place() {
    // The module may read through one binding what it stored through the other.
    let ranges = [range(0x1000, 0x100, false), range(0x1080, 0x100, true)];
    assert_eq!(copy_plan(&ranges, &[true; 2], true), [false, false]);
    let ranges = [range(0x1000, 0x100, true), range(0x1080, 0x100, true)];
    assert_eq!(copy_plan(&ranges, &[true; 2], true), [false, false]);
    // Two ranges only read over the same bytes are both copied.
    let ranges = [range(0x1000, 0x100, false), range(0x1080, 0x100, false)];
    assert_eq!(copy_plan(&ranges, &[true; 2], true), [true, true]);
}

#[test]
fn a_large_range_and_the_ranges_past_the_dispatchs_share_stay_in_place() {
    // A V# over a pool: hundreds of MiB of which the module reads a few dwords.
    let pool = range(0x8_4802_2000, 0x21df_e000, false);
    let small = range(0x1000, 64, false);
    assert_eq!(copy_plan(&[pool, small], &[true; 2], true), [false, true]);
    let ranges: Vec<LaneRange> = (0..6).map(|at| range(at << 32, COPY_MOST, false)).collect();
    let copied = copy_plan(&ranges, &[true; 6], true);
    let within = (COPIES_MOST / COPY_MOST) as usize;
    assert_eq!(copied.iter().filter(|it| **it).count(), within);
    assert!(copied[..within].iter().all(|it| *it));
}

/// FLWIN C7: First Light's one-group dispatch stores into 1 MiB at `0x86ff78100` (bound in
/// place once it has a piece of its own) and reads a few small ranges. Its stored range stays
/// in place; its small ones, and the skinning dispatch's stored range, are still copied.
#[test]
fn a_few_groups_bind_a_large_stored_range_in_place() {
    let ranges = [
        range(0x8_6ff7_8100, 0x10_0000, true),
        range(0x8_7008_0e00, 0x30, true),
        range(0x8_58b1_0400, 0x220, false),
    ];
    assert_eq!(
        copy_plan_for(&ranges, &[true; 3], true, 1),
        [false, true, true]
    );
    assert_eq!(
        copy_plan_for(&ranges, &[true; 3], true, 16),
        [true, true, true]
    );
    assert_eq!(copy_plan_for(&skinning(), &[true; 4], true, 198), [true; 4]);
    // A range that doesn't fit in place is copied whatever the groups.
    assert_eq!(
        copy_plan_for(&ranges, &[false, true, true], true, 1),
        [true; 3]
    );
}

/// First Light's cutscene skinning (program c4db1f37, 198 groups): two ranges each bound twice,
/// read and stored. Each pair is one slot, so both are copied: before, they stayed in place and
/// the dispatch read 600 KiB across the bus (about 10 ms of device time).
#[test]
fn the_same_range_read_and_stored_is_copied_as_one() {
    let (first, second) = (0x8_6825_4bb0, 0x8_6827_9d50);
    let ranges = [
        range(0x8_6822_fa10, 0x2_51a0, false),
        range(first, 0x2_51a0, false),
        range(second, 0x2_51a0, false),
        range(first, 0x2_51a0, true),
        range(second, 0x2_51a0, true),
    ];
    assert_eq!(copy_plan_for(&ranges, &[true; 5], true, 198), [true; 5]);
    // A pair is placed as one: stored and large for its few groups, both stay in place.
    assert_eq!(
        copy_plan_for(&ranges, &[true; 5], true, 1),
        [true, false, false, false, false]
    );
    // A range overlapping a stored one without being it still keeps both in place.
    let overlapping = [
        range(first, 0x2_51a0, false),
        range(first + 4, 0x2_51a0, true),
    ];
    assert_eq!(copy_plan(&overlapping, &[true; 2], true), [false, false]);
}
