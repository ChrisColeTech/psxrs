use std::time::Duration;

use super::{Phase, Totals};

/// A phase's time is its own, its result is passed on, and taking the totals clears them.
/// (Its own totals: device tests of the same program may draw meanwhile.)
#[test]
fn phases_are_counted_apart_and_taken_once() {
    let totals = Totals::new();
    let pause = Duration::from_millis(20);
    assert_eq!(totals.timed(Phase::Draws, || 7), 7);
    totals.timed(Phase::Draws, || std::thread::sleep(pause));
    totals.timed(Phase::Present, || ());
    let taken = totals.take();
    let found = |name| taken.iter().find(|phase| phase.0 == name).copied();
    let draws = found("draws").unwrap_or_default();
    let present = found("present").unwrap_or_default();
    assert_eq!((draws.1, present.1), (2, 1));
    assert_eq!(found("programs"), Some(("programs", 0, Duration::ZERO)));
    assert!(draws.2 >= pause && present.2 < pause, "{taken:?}");
    let again = totals.take();
    assert!(again.iter().all(|phase| phase.1 == 0 && phase.2.is_zero()));
}
