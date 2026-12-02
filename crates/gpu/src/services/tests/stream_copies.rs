use std::time::Duration;

use super::{StreamCopies, Totals};

/// Uploads are counted with their bytes and time, and taken once.
#[test]
fn stream_copies_are_counted_and_taken_once() {
    let totals = Totals::new();
    totals.add(4096, Duration::from_millis(2));
    totals.add(100, Duration::from_millis(1));
    let wanted = StreamCopies {
        uploaded: 2,
        bytes: 4196,
        time: Duration::from_millis(3),
    };
    assert_eq!(totals.take(), wanted);
    assert_eq!(totals.take(), StreamCopies::default());
}
