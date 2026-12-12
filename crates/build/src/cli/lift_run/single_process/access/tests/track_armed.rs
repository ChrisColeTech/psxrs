//! `Tracker::armed_writes` (`docs/waves/BIND-FL.md`): a range whose pages a look armed gives a
//! value that stays while nothing writes it; a CPU write to it (the guard's fault), a device
//! write, an import or a mapping change moves it or makes it `None`, so a use that compares
//! the value never misses a write; a page not armed gives `None`.

use super::super::tests::fake::{PAGE, tracker};

/// Pages 2..6, as `track.rs`'s tests look at them.
const RANGE: (u64, u64) = (2 * PAGE + 100, 3 * PAGE + 200);

#[test]
fn a_cpu_write_between_two_draws_is_seen_by_the_second() {
    let (tracker, fake) = tracker();
    assert_eq!(
        tracker.armed_writes(RANGE.0, RANGE.1),
        None,
        "never looked at: not armed"
    );
    // The first draw's look arms the range.
    tracker.watch(RANGE.0, RANGE.1, None);
    let first = tracker.armed_writes(RANGE.0, RANGE.1).expect("armed");
    assert_eq!(tracker.armed_writes(RANGE.0, RANGE.1), Some(first));
    // Between the draws, the CPU writes page 4: its fault disarms it.
    fake.write(4);
    assert_eq!(tracker.armed_writes(RANGE.0, RANGE.1), None);
    // Another look arms it again; the value is not the first draw's.
    tracker.watch(RANGE.0, RANGE.1, None);
    let again = tracker.armed_writes(RANGE.0, RANGE.1).expect("armed again");
    assert_ne!(again, first, "the write moved the count");
}

#[test]
fn device_writes_imports_and_mapping_changes_move_it() {
    let (tracker, _fake) = tracker();
    tracker.watch(RANGE.0, RANGE.1, None);
    let armed = || tracker.armed_writes(RANGE.0, RANGE.1);
    let before = armed().expect("armed");
    tracker.device_wrote(&[(3 * PAGE, 16)]);
    let after_device = armed().expect("still armed: the device writes without a fault");
    assert_ne!(after_device, before);
    tracker.importing(4 * PAGE, PAGE, &mut || ());
    assert_eq!(armed(), None, "an import disarms its pages");
    tracker.watch(RANGE.0, RANGE.1, None);
    let rearmed = armed().expect("armed");
    tracker.changing((5 * PAGE, PAGE), || ());
    assert_eq!(armed(), None, "a mapping change disarms its pages");
    tracker.plain(5 * PAGE, PAGE);
    tracker.watch(RANGE.0, RANGE.1, None);
    let moved = armed().expect("armed");
    assert_ne!(moved.layout, rearmed.layout, "the layout moved");
}

#[test]
fn a_range_with_a_page_that_cannot_be_armed_gives_none() {
    let (tracker, _fake) = tracker();
    // Pages 64 and up are not committed read-write: never armed.
    let outside = (63 * PAGE, 2 * PAGE);
    tracker.watch(outside.0, outside.1, None);
    assert_eq!(tracker.armed_writes(outside.0, outside.1), None);
    assert_eq!(tracker.armed_writes(0, 0), None, "an empty range");
}
