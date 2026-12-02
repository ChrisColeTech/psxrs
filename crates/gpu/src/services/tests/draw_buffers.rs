use std::time::Duration;

use super::{DrawBuffers, Totals};

/// Made and freed are counted apart, with their bytes and time, and taken once.
#[test]
fn draw_buffers_are_counted_and_taken_once() {
    let totals = Totals::new();
    totals.add(false, 4 << 20, Duration::from_millis(2));
    totals.add(false, 1 << 20, Duration::from_millis(1));
    totals.add(true, 4 << 20, Duration::from_millis(3));
    let wanted = DrawBuffers {
        made: 2,
        made_bytes: 5 << 20,
        made_time: Duration::from_millis(3),
        freed: 1,
        freed_bytes: 4 << 20,
        freed_time: Duration::from_millis(3),
    };
    assert_eq!(totals.take(), wanted);
    assert_eq!(totals.take(), DrawBuffers::default());
}
