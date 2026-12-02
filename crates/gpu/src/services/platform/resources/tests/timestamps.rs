use std::time::Duration;

use super::elapsed;

/// Ticks become nanoseconds by the period, bits above the valid ones are ignored, and a
/// counter that wrapped between the two still gives the time between them.
#[test]
fn ticks_are_masked_wrapped_and_scaled() {
    assert_eq!(elapsed([100, 1_100], 64, 1.0), Duration::from_nanos(1_000));
    assert_eq!(elapsed([100, 1_100], 64, 0.5), Duration::from_nanos(500));
    let junk = 0xab << 48;
    assert_eq!(elapsed([junk | 10, 30], 48, 2.0), Duration::from_nanos(40));
    let top = (1 << 36) - 5;
    assert_eq!(elapsed([top, 5], 36, 1.0), Duration::from_nanos(10));
    assert_eq!(elapsed([u64::MAX - 1, 3], 64, 1.0), Duration::from_nanos(5));
}
