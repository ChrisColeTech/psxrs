//! The macOS write watch's answers against a stand-in page protection: "unchanged" only when no
//! page of the range was written by the CPU (disarmed) or the device since the look, nothing
//! was mapped or protected meanwhile, and every page could be armed; never otherwise.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use os::watch::Stamp;

use super::super::track_pages::{Seen, Table};
use super::{Protection, Tracker};
use crate::constants::track::{GUARD_PAGE_SHIFT, HOT_HARVESTS, HOT_SKIP};

const PAGE: u64 = 1 << GUARD_PAGE_SHIFT;

#[derive(Default)]
pub(super) struct Fake {
    plain: Mutex<HashSet<u64>>,
    armed: Mutex<HashSet<u64>>,
    arm_calls: Mutex<u64>,
    writes: Mutex<u64>,
}

impl Fake {
    /// A CPU write: the guard's fault disarms the page.
    pub(super) fn write(&self, page: u64) {
        if self.armed.lock().unwrap().remove(&page) {
            *self.writes.lock().unwrap() += 1;
        }
    }
}

struct Shared(Arc<Fake>);

impl Protection for Shared {
    fn pages(&self) -> u64 {
        1024
    }
    fn armed(&self, page: u64) -> bool {
        self.0.armed.lock().unwrap().contains(&page)
    }
    fn arm(&self, first: u64, count: u64) -> u64 {
        *self.0.arm_calls.lock().unwrap() += 1;
        let plain = self.0.plain.lock().unwrap();
        let mut armed = self.0.armed.lock().unwrap();
        (first..first + count)
            .filter(|page| plain.contains(page) && armed.insert(*page))
            .count() as u64
    }
    fn disarm(&self, first: u64, count: u64) {
        let mut armed = self.0.armed.lock().unwrap();
        for page in first..first + count {
            armed.remove(&page);
        }
    }
    fn writes(&self) -> u64 {
        *self.0.writes.lock().unwrap()
    }
    fn set_plain(&self, first: u64, count: u64, plain: bool) {
        self.disarm(first, count);
        let mut set = self.0.plain.lock().unwrap();
        for page in first..first + count {
            match plain {
                true => set.insert(page),
                false => set.remove(&page),
            };
        }
    }
}

/// A tracker whose pages 0..64 are committed read-write.
pub(super) fn tracker() -> (Tracker, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    let tracker = Tracker::new(Box::new(Shared(Arc::clone(&fake))));
    tracker.changing((0, 64 * PAGE), || ());
    tracker.plain(0, 64 * PAGE);
    (tracker, fake)
}

/// A look at pages 2..6 (part of 2, all of 3-4, part of 5).
const RANGE: (u64, u64) = (2 * PAGE + 100, 3 * PAGE + 200);

fn look(tracker: &Tracker, since: Option<Stamp>) -> (Stamp, bool) {
    let watched = tracker.watch(RANGE.0, RANGE.1, since);
    (watched.stamp.expect("a stamp"), watched.unchanged)
}

#[test]
fn a_range_nothing_wrote_is_unchanged_and_a_cpu_write_changes_it() {
    let (tracker, fake) = tracker();
    let (first, unchanged) = look(&tracker, None);
    assert!(!unchanged, "nothing to compare with");
    let (second, unchanged) = look(&tracker, Some(first));
    assert!(unchanged, "the first look armed every page");
    fake.write(4);
    let (third, unchanged) = look(&tracker, Some(second));
    assert!(!unchanged);
    assert_eq!(
        tracker.written_since(RANGE.0, RANGE.1, second),
        Some(vec![(4 * PAGE, PAGE)])
    );
    assert!(
        look(&tracker, Some(third)).1,
        "the third look armed page 4 again"
    );
    assert!(
        !look(&tracker, Some(second)).1,
        "but since the second, page 4 was written"
    );
}

#[test]
fn a_device_write_changes_the_range_and_is_listed() {
    let (tracker, _) = tracker();
    let (first, _) = look(&tracker, None);
    let (second, _) = look(&tracker, Some(first));
    tracker.device_wrote(&[(5 * PAGE + 8, 4), (40 * PAGE, 4)]);
    let (third, unchanged) = look(&tracker, Some(second));
    assert!(!unchanged);
    let edge = 5 * PAGE..RANGE.0 + RANGE.1;
    assert_eq!(
        tracker.written_since(RANGE.0, RANGE.1, second),
        Some(vec![(edge.start, edge.end - edge.start)])
    );
    assert!(look(&tracker, Some(third)).1);
}

#[test]
fn a_mapping_change_meanwhile_or_during_the_look_is_never_unchanged() {
    let (tracker, _) = tracker();
    let (first, _) = look(&tracker, None);
    tracker.changing((200 * PAGE, PAGE), || ());
    assert!(!look(&tracker, Some(first)).1, "a change after the look");
    assert_eq!(tracker.written_since(RANGE.0, RANGE.1, first), None);
    let during = tracker.changing((300 * PAGE, PAGE), || look(&tracker, None).0);
    assert!(
        !look(&tracker, Some(during)).1,
        "a look made during a change"
    );
    let (settled, _) = look(&tracker, None);
    assert!(look(&tracker, Some(settled)).1);
}

#[test]
fn a_change_of_the_range_itself_unplains_it_until_it_is_plain_again() {
    let (tracker, fake) = tracker();
    let (first, _) = look(&tracker, None);
    tracker.changing((3 * PAGE, PAGE), || ());
    assert!(!fake.plain.lock().unwrap().contains(&3));
    let (second, _) = look(&tracker, Some(first));
    assert!(
        !look(&tracker, Some(second)).1,
        "page 3 can't be armed: never unchanged"
    );
    tracker.plain(3 * PAGE, PAGE);
    let (third, _) = look(&tracker, None);
    assert!(look(&tracker, Some(third)).1);
}

#[test]
fn a_hot_page_is_left_unarmed_and_always_reported_written() {
    let (tracker, fake) = tracker();
    let armed = || fake.armed.lock().unwrap().contains(&3);
    // The first look found it written (never looked at); each later one after a write.
    let (mut since, mut writes) = (look(&tracker, None).0, 1);
    while armed() {
        fake.write(3);
        let (stamp, unchanged) = look(&tracker, Some(since));
        assert!(!unchanged);
        (since, writes) = (stamp, writes + 1);
    }
    assert_eq!(
        writes, HOT_HARVESTS,
        "hot at that many written looks in a row"
    );
    let calls = *fake.arm_calls.lock().unwrap();
    for _ in 0..HOT_SKIP {
        let (stamp, unchanged) = look(&tracker, Some(since));
        assert!(
            !unchanged,
            "an unarmed page is written as far as anyone knows"
        );
        assert!(!armed());
        since = stamp;
    }
    assert_eq!(
        *fake.arm_calls.lock().unwrap(),
        calls,
        "nothing to arm meanwhile"
    );
    let (stamp, unchanged) = look(&tracker, Some(since));
    assert!(!unchanged && armed(), "armed again after the skip");
    assert!(look(&tracker, Some(stamp)).1);
}

#[test]
fn an_import_disarms_and_ranges_outside_the_window_are_unknown() {
    let (tracker, fake) = tracker();
    let (first, _) = look(&tracker, None);
    let mut armed_meanwhile = None;
    tracker.importing(4 * PAGE, PAGE, &mut || {
        armed_meanwhile = Some(fake.armed.lock().unwrap().contains(&4));
    });
    assert_eq!(
        armed_meanwhile,
        Some(false),
        "the import ran, with its page unarmed"
    );
    assert!(!look(&tracker, Some(first)).1);
    assert_eq!(tracker.watch(1023 * PAGE, 2 * PAGE, None).stamp, None);
    assert_eq!(tracker.watch(8, 0, None).stamp, None);
}

#[test]
fn table_entries_pack_and_unused_pages_read_as_never_looked_at() {
    let mut table = Table::default();
    assert_eq!(table.get(1 << 26), Seen::default());
    let seen = Seen {
        last: (1 << 47) + 5,
        streak: 3,
        skip: 64,
    };
    table.set(1 << 26, seen);
    table.set(7, Seen::default());
    assert_eq!(table.get(1 << 26), seen);
    assert_eq!(table.get((1 << 26) + 1), Seen::default());
}

/// A range found clean is answered from what was kept of it (`track_clean.rs`): a write
/// elsewhere leaves it unchanged; one in it (CPU or device) or a layout change does not.
#[test]
fn a_clean_range_stays_unchanged_only_until_something_in_it_is_written() {
    let (tracker, fake) = tracker();
    let (first, _) = look(&tracker, None);
    let (second, _) = look(&tracker, Some(first));
    for _ in 0..3 {
        assert!(look(&tracker, Some(second)).1, "kept clean");
    }
    tracker.watch(40 * PAGE, PAGE, None);
    fake.write(40);
    assert!(look(&tracker, Some(second)).1, "a write elsewhere");
    fake.write(3);
    assert!(!look(&tracker, Some(second)).1, "a write in it");
    let (third, _) = look(&tracker, Some(second));
    tracker.device_wrote(&[(5 * PAGE, 8)]);
    assert!(!look(&tracker, Some(third)).1, "the device wrote in it");
    let (fourth, _) = look(&tracker, Some(third));
    tracker.changing((60 * PAGE, PAGE), || ());
    assert!(!look(&tracker, Some(fourth)).1, "the layout changed");
}
