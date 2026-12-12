//! Which copies a lane dispatch binds again (`wave_lane_kept.rs`): the open run's copy of a
//! read-only range, until anything recorded may write it.

use super::super::LaneRange;
use super::Kept;
use crate::services::platform::wave_stream::Writes;

/// A read-only range of First Light's `10c775d9`: 255 KiB of one buffer.
fn range(address: u64, padded: Option<u64>) -> LaneRange {
    LaneRange {
        binding: 1,
        address,
        bytes: 0x3_f8c0,
        stored: false,
        padded,
        before: None,
    }
}

const AT: u64 = 0x9_0bc7_fb80;
const SLOT: (u64, u64, bool) = (0x4000, 0x3_f8c0, false);

fn kept(run: u64) -> Kept {
    let mut kept = Kept::default();
    kept.keep((run, &range(AT, None), false), SLOT);
    kept
}

#[test]
fn the_runs_copy_of_a_read_only_range_is_bound_again() {
    let mut kept = kept(7);
    let found = kept.find((7, &range(AT, None), false), &Writes::default());
    let found = found.expect("the copy");
    assert_eq!((found.slot, found.size, found.filled), SLOT);
}

#[test]
fn another_run_binds_nothing_kept() {
    let mut kept = kept(7);
    assert!(
        kept.find((8, &range(AT, None), false), &Writes::default())
            .is_none()
    );
    assert!(
        kept.find((7, &range(AT, None), false), &Writes::default())
            .is_none(),
        "the old run's copies are gone"
    );
}

#[test]
fn a_store_recorded_since_over_any_of_its_bytes_makes_it_stale() {
    let mut kept = kept(7);
    let mut writes = Writes::default();
    writes.stored(AT + 0x3_f000, 4);
    assert!(kept.find((7, &range(AT, None), false), &writes).is_none());
    assert!(
        kept.find((7, &range(AT, None), false), &Writes::default())
            .is_none(),
        "a stale copy is let go"
    );
    let mut kept = self::kept(7);
    let mut apart = Writes::default();
    apart.stored(AT + 0x3_f8c0, 4);
    assert!(kept.find((7, &range(AT, None), false), &apart).is_some());
}

#[test]
fn a_queued_copy_or_a_dispatch_that_may_write_anything_makes_it_stale() {
    let mut writes = Writes::default();
    writes.queue(AT + 0x100, 0x40, None);
    assert!(
        kept(7)
            .find((7, &range(AT, None), false), &writes)
            .is_none()
    );
    let mut any = Writes::default();
    any.add(None);
    assert!(kept(7).find((7, &range(AT, None), false), &any).is_none());
}

#[test]
fn a_range_the_dispatch_stores_is_neither_kept_nor_bound_again() {
    let mut kept = Kept::default();
    kept.keep((7, &range(AT, None), true), SLOT);
    assert!(
        kept.find((7, &range(AT, None), false), &Writes::default())
            .is_none()
    );
    let mut kept = self::kept(7);
    assert!(
        kept.find((7, &range(AT, None), true), &Writes::default())
            .is_none()
    );
}

#[test]
fn another_padding_is_another_range_and_a_reset_lets_all_go() {
    let mut kept = kept(7);
    let padded = range(AT, Some(0x4_0000));
    assert!(kept.find((7, &padded, false), &Writes::default()).is_none());
    kept.clear();
    assert!(
        kept.find((7, &range(AT, None), false), &Writes::default())
            .is_none()
    );
}
