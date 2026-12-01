use std::time::Duration;

use super::{Phase, take_phases, timed};

/// A phase's time is its own, its result is passed on, and taking the totals clears them. (One
/// test: the totals are the process's, and no other unit test draws.)
#[test]
fn phases_are_counted_apart_and_taken_once() {
    take_phases();
    let pause = Duration::from_millis(20);
    assert_eq!(timed(Phase::Draws, || 7), 7);
    timed(Phase::Draws, || std::thread::sleep(pause));
    timed(Phase::Present, || ());
    let taken = take_phases();
    let counts: Vec<_> = taken
        .iter()
        .map(|(name, count, _)| (*name, *count))
        .collect();
    assert_eq!(counts[4], ("draws", 2));
    assert_eq!((counts[0], counts[6]), (("programs", 0), ("present", 1)));
    assert!(taken[4].2 >= pause && taken[6].2 < pause, "{taken:?}");
    assert!(
        take_phases()
            .iter()
            .all(|(_, count, total)| *count == 0 && total.is_zero())
    );
}
