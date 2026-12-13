//! Which copies a lane dispatch binds again (`wave_lane_kept.rs`): the open run's copy of a
//! read-only range, until anything recorded may write it.

use super::super::LaneRange;
use super::Kept;
use crate::model::Error;
use crate::services::platform::wave_stream::Writes;
use std::sync::Mutex;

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

// A previous, sent run read LABEL. The label proof can become ready while
// recording a later run whose ranges are all far away from LABEL.
const LABEL: u64 = 0x1000;

struct Run {
    opened: u64,
    writes: Writes,
    full: bool,
}

fn full(run: &Run) -> bool {
    run.full
}

fn send(run: &mut Run) -> Result<(), Error> {
    assert!(run.full);
    run.full = false;
    run.opened += 1;
    Ok(())
}

fn begin(run: &mut Run) -> Result<u64, Error> {
    assert!(!run.full);
    Ok(run.opened)
}

#[test]
fn landing_a_label_cannot_hide_an_intervening_store_from_a_kept_lookup() {
    let mut writes = Writes::default();
    writes.read(Some((LABEL, 4)));
    writes.read(Some((AT, SLOT.1)));
    // A different, narrower binding stores into the middle of the cached range.
    // It does not evict the larger key: the next lookup relies on Writes::touch.
    writes.stored(AT + 128, 4);
    assert!(writes.reaches(LABEL, 4, true).is_some());
    assert!(!writes.touch(LABEL, 4));
    let mut copies = kept(7);
    let mut narrow = range(AT + 128, None);
    narrow.bytes = 4;
    narrow.stored = true;
    assert!(copies.find((7, &narrow, true), &writes).is_none());
    let flight = Mutex::new(Some(Run {
        opened: 7,
        writes,
        full: false,
    }));

    // The landing thread tries between command selection and copy lookup. If
    // allowed in, model successful retirement by clearing the write history.
    let retire = || {
        let Ok(mut held) = flight.try_lock() else {
            return false;
        };
        let run = held.as_mut().unwrap();
        assert!(run.writes.reaches(LABEL, 4, true).is_some());
        run.writes = Writes::default();
        true
    };
    // Also take the gap if selection releases and reacquires before lookup.
    let attempt = || std::thread::scope(|scope| scope.spawn(retire).join().unwrap());
    let selected = std::cell::Cell::new(false);
    let lock = || {
        if selected.replace(true) {
            assert!(attempt());
        }
        flight.lock().unwrap()
    };
    super::recording(lock, full, send, begin, |run, opened| {
        let landed = attempt();
        let found = copies.find((opened, &range(AT, None), false), &run.writes);
        assert!(
            found.is_none(),
            "bound old scratch across the store: {found:?}"
        );
        assert!(!landed);
        Ok(())
    })
    .unwrap();
    assert!(attempt(), "host can retire after recording");
}

#[test]
fn a_full_run_rolls_before_selection_and_a_failed_send_never_places() {
    let flight = Mutex::new(Some(Run {
        opened: 7,
        writes: Writes::default(),
        full: true,
    }));
    let lock = || flight.lock().unwrap();
    let fail = |_: &mut Run| Err(Error::Driver("send failed".into()));
    let result: Result<(), _> = super::recording(lock, full, fail, begin, |_, _| panic!());
    assert!(matches!(result, Err(Error::Driver(_))));
    let mut copies = kept(7);
    super::recording(lock, full, send, begin, |run, opened| {
        assert_eq!(opened, 8);
        assert!(
            copies
                .find((opened, &range(AT, None), false), &run.writes)
                .is_none()
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn an_unrelated_label_allows_reuse_but_failed_open_does_not_record() {
    let mut writes = Writes::default();
    writes.read(Some((AT, SLOT.1)));
    assert!(writes.reaches(LABEL, 4, true).is_none());
    let flight = Mutex::new(Some(Run {
        opened: 7,
        writes,
        full: false,
    }));
    let lock = || flight.lock().unwrap();
    let fail = |_: &mut Run| Err::<u64, _>(Error::Driver("oldest wait failed".into()));
    let result: Result<(), _> = super::recording(lock, full, send, fail, |_, _| panic!());
    assert!(matches!(result, Err(Error::Driver(_))));
    let mut copies = kept(7);
    super::recording(lock, full, send, begin, |run, opened| {
        let copy = copies.find((opened, &range(AT, None), false), &run.writes);
        assert_eq!(copy.unwrap().slot, SLOT.0);
        Ok(())
    })
    .unwrap();
}
