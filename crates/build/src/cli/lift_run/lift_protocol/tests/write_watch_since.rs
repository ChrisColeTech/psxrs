use os::watch::Stamp;

use super::super::{Pages, Tracker};
use crate::constants::guest::{WATCH_PAGE, WATCH_REMEMBERED};

fn tracker_with(reports: &[&[u64]]) -> Tracker {
    let tracker = Tracker::default();
    let mut pages = tracker.pages.lock().unwrap();
    for listed in reports {
        pages.record(listed.iter().copied());
    }
    drop(pages);
    tracker
}

#[test]
fn only_pages_listed_after_the_stamp_are_written_since() {
    let mut pages = Pages::default();
    let first = pages.record([10, 11, 20]);
    pages.record([12, 13, 30]);
    pages.record([13, 15]);
    let runs = pages.written_pages(10..=20, first).unwrap();
    assert_eq!(
        runs,
        vec![12..=13, 15..=15],
        "11 and 20 were last listed by the first report"
    );
    assert_eq!(
        pages.written_pages(10..=20, 3),
        Some(vec![]),
        "nothing since the last report"
    );
}

#[test]
fn byte_ranges_are_page_aligned_merged_and_clipped_to_the_range() {
    let tracker = tracker_with(&[&[], &[4, 5, 7]]);
    let since = Stamp {
        epoch: 1,
        layout: 0,
    };
    let (address, length) = (4 * WATCH_PAGE + 0x10, 3 * WATCH_PAGE + 0x20);
    let written = tracker.written_since(address, length, since).unwrap();
    // Pages 4 and 5 merge, cut at the range's start; page 7 is cut at its end (+0x30 in it).
    let end = address + length;
    assert_eq!(
        written,
        vec![
            (address, 6 * WATCH_PAGE - address),
            (7 * WATCH_PAGE, end - 7 * WATCH_PAGE)
        ]
    );
}

#[test]
fn a_moved_layout_or_a_lost_record_cannot_say() {
    let tracker = tracker_with(&[&[1]]);
    let since = Stamp {
        epoch: 1,
        layout: 0,
    };
    assert!(tracker.written_since(0, WATCH_PAGE * 4, since).is_some());
    tracker.changing(|| ());
    assert_eq!(
        tracker.written_since(0, WATCH_PAGE * 4, since),
        None,
        "a MAP since the stamp"
    );
    let mut pages = Pages::default();
    let old = pages.record([1]);
    pages.record(0..WATCH_REMEMBERED as u64);
    pages.record([2]);
    assert_eq!(
        pages.written_pages(0..=4, old),
        None,
        "the record started over since"
    );
    assert_eq!(tracker.written_since(0, 0, since), None, "an empty range");
}
