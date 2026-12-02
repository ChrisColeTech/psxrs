use std::time::Duration;

use super::{NewTargets, Totals};

/// Those that take another's place are counted as made too, and all are taken once.
#[test]
fn new_targets_are_counted_and_taken_once() {
    let totals = Totals::new();
    for (replaces, milliseconds) in [(false, 1), (true, 2), (false, 4)] {
        totals.add(replaces, Duration::from_millis(milliseconds));
    }
    let wanted = NewTargets {
        made: 3,
        replaced: 1,
        time: Duration::from_millis(7),
    };
    assert_eq!(totals.take(), wanted);
    assert_eq!(totals.take(), NewTargets::default());
}
