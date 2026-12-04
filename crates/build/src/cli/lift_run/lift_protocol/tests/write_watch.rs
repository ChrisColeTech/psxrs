use std::sync::atomic::Ordering;

use os::watch::{Stamp, Watched};

use super::{MOVING, Pages, Tracker, pages_of, same_layout};
use crate::constants::guest::{WATCH_PAGE, WATCH_REMEMBERED, WINDOW_SIZE};
use crate::services::platform::ProcessMemory;

const PAGE: u64 = WATCH_PAGE;
#[path = "watch_cost.rs"]
mod cost;
#[path = "watch_many.rs"]
mod many;
#[path = "watch_scratch.rs"]
mod scratch;

#[test]
fn a_range_touches_every_page_it_overlaps() {
    assert_eq!(pages_of(0, 1), Some(0..=0));
    assert_eq!(pages_of(0, PAGE), Some(0..=0));
    assert_eq!(pages_of(PAGE - 1, 2), Some(0..=1));
    assert_eq!(pages_of(3 * PAGE + 5, 2 * PAGE), Some(3..=5));
    assert_eq!(pages_of(5, 0), None);
    let last = (WINDOW_SIZE - 1) / PAGE;
    assert_eq!(pages_of(WINDOW_SIZE - 8, 8), Some(last..=last));
    assert_eq!(pages_of(WINDOW_SIZE - 8, 9), None);
    assert_eq!(pages_of(u64::MAX, 2), None);
}

#[test]
fn a_page_reported_after_the_look_is_a_change_and_one_before_is_not() {
    let mut pages = Pages::default();
    let early = pages.record([7, 8]);
    let look = pages.record([]);
    assert!(pages.unchanged(7..=8, look), "reported before the look");
    assert!(
        pages.unchanged(7..=8, early),
        "reported by the look `early` itself"
    );
    pages.record([9]);
    assert!(pages.unchanged(7..=8, look), "another page");
    assert!(!pages.unchanged(8..=9, look), "page 9 since");
    let again = pages.record([]);
    assert!(pages.unchanged(9..=9, again));
    pages.record([7]);
    assert!(
        !pages.unchanged(7..=7, again),
        "a page listed again moves forward"
    );
}

#[test]
fn a_look_from_before_a_start_over_is_never_unchanged() {
    let mut pages = Pages::default();
    // Full after `old`'s report, so the next report starts over.
    pages.record(0..WATCH_REMEMBERED as u64 - 1);
    let old = pages.record([u64::MAX - 2]);
    assert!(pages.unchanged(0..=0, old));
    let next = pages.record([u64::MAX - 1]);
    assert!(
        !pages.unchanged(0..=0, old),
        "what was recorded before is gone"
    );
    assert!(pages.unchanged(0..=0, next));
}

#[test]
fn a_change_under_way_or_since_is_never_the_same_layout() {
    let tracker = Tracker::default();
    let before = tracker.layout();
    assert!(same_layout(before, tracker.layout()));
    let during = tracker.changing(|| tracker.layout());
    assert_eq!(during, MOVING);
    assert!(!same_layout(during, tracker.layout()));
    assert!(!same_layout(before, tracker.layout()), "one request since");
    // Two at once: the first one ending doesn't make the layout settled.
    let overlapped = tracker.changing(|| {
        tracker.changing(|| ());
        tracker.layout()
    });
    assert_eq!(overlapped, MOVING);
    assert!(same_layout(tracker.layout(), tracker.layout()));
}

/// A failed or impossible report is "unknown", and a failure turns the tracker off.
#[test]
fn memory_that_cannot_say_is_never_unchanged() {
    let tracker = Tracker::default();
    let memory = ProcessMemory::this_process().expect("handle");
    let since = Some(Stamp::default());
    assert_eq!(tracker.watch(&memory, 0, (0, 0), since), Watched::unknown());
    // This process's memory at 64 KB is not a write-watch reservation.
    assert_eq!(
        tracker.watch(&memory, 0, (0x1_0000, 8), since),
        Watched::unknown()
    );
    assert!(tracker.off.load(Ordering::Relaxed));
    let watched = crate::services::platform::watched_pages(1);
    assert_eq!(
        tracker.watch(&memory, watched, (0, 8), since),
        Watched::unknown(),
        "off"
    );
}

/// The whole path on a real reservation with a write watch: host writes are seen by any
/// later look at their page, whichever look reported them first, and a mapping change since a
/// look makes it changed.
#[test]
fn writes_and_mapping_changes_are_seen_by_every_later_look() {
    let memory = ProcessMemory::this_process().expect("handle");
    let base = crate::services::platform::watched_pages(4);
    assert_ne!(base, 0);
    let tracker = Tracker::default();
    let look = |range: (u64, u64), since: Option<Stamp>| tracker.watch(&memory, base, range, since);
    let all = (0, 4 * PAGE);
    let first = look(all, None);
    assert!(
        first.stamp.is_some() && !first.unchanged,
        "nothing to compare with"
    );
    let quiet = look(all, first.stamp);
    assert!(quiet.unchanged, "nothing written");
    memory.write(base + PAGE + 8, &[1, 2, 3]).expect("write");
    assert!(look((0, PAGE), quiet.stamp).unchanged, "page 0 only");
    let seen = look(all, quiet.stamp);
    assert!(!seen.unchanged, "page 1 was written");
    assert!(
        !look((PAGE, 8), quiet.stamp).unchanged,
        "recorded by the look before"
    );
    assert!(look((PAGE, 8), seen.stamp).unchanged, "nothing since");
    memory.write(base + 3 * PAGE - 2, &[9; 4]).expect("write");
    assert!(
        !look((3 * PAGE, 1), seen.stamp).unchanged,
        "across pages 2 and 3"
    );
    let settled = look(all, None);
    tracker.changing(|| ());
    assert!(
        !look(all, settled.stamp).unchanged,
        "a MAP, UNMAP or PROTECT since"
    );
    let during = tracker.changing(|| look(all, None));
    assert!(
        !look(all, during.stamp).unchanged,
        "looked while one was under way"
    );
}
