use os::watch::Stamp;

use super::super::{Pages, Tracker};
use crate::constants::guest::{WATCH_MOVED_KEPT, WATCH_PAGE};

/// A tracker that has made one report (number 1), and the stamp of a look at it.
fn tracker() -> (Tracker, Stamp) {
    let tracker = Tracker::default();
    let epoch = tracker.pages.lock().unwrap().record([]);
    let layout = tracker.layout();
    (tracker, Stamp { epoch, layout })
}

fn unchanged(tracker: &Tracker, pages: std::ops::RangeInclusive<u64>, since: Stamp) -> bool {
    let layout = tracker.layout();
    super::super::same_layout(since.layout, layout)
        && tracker.pages.lock().unwrap().unchanged(pages, since.epoch)
}

#[test]
fn a_change_elsewhere_leaves_a_range_unchanged_and_one_over_it_does_not() {
    let (tracker, since) = tracker();
    tracker.changing_at(|| ((), Some((100 * WATCH_PAGE, 4 * WATCH_PAGE))));
    assert!(unchanged(&tracker, 0..=99, since), "below the change");
    assert!(unchanged(&tracker, 104..=200, since), "above it");
    assert!(!unchanged(&tracker, 103..=110, since), "its last page");
    let written = tracker.written_since(99 * WATCH_PAGE, 2 * WATCH_PAGE, since);
    assert_eq!(written, None, "a moved range is read whole");
    let elsewhere = tracker.written_since(0, 2 * WATCH_PAGE, since);
    assert_eq!(elsewhere, Some(vec![]));
}

#[test]
fn a_change_with_no_range_moves_every_layout() {
    let (tracker, since) = tracker();
    tracker.changing(|| ());
    assert!(!unchanged(&tracker, 0..=0, since));
    assert_eq!(tracker.written_since(0, WATCH_PAGE, since), None);
}

#[test]
fn a_look_during_a_change_is_never_unchanged() {
    let (tracker, since) = tracker();
    let during = tracker.changing_at(|| (tracker.layout(), Some((0x10_0000, WATCH_PAGE))));
    let stamp = Stamp {
        epoch: since.epoch,
        layout: during,
    };
    assert!(
        !unchanged(&tracker, 0..=0, stamp),
        "a stamp taken while moving"
    );
}

#[test]
fn too_many_changes_drop_the_older_half_and_raise_the_floor() {
    let mut pages = Pages::default();
    let old = pages.record([]);
    for at in 0..WATCH_MOVED_KEPT as u64 + 1 {
        pages.record_moved(1000 + at..=1000 + at);
    }
    assert!(
        !pages.unchanged(0..=0, old),
        "the dropped changes can't be ruled out"
    );
    let late = pages.record([]);
    assert!(pages.unchanged(0..=0, late));
}
