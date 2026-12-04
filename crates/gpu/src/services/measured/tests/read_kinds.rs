use std::time::Duration;

use super::{LOOKS, counted, read_kinds};

/// Real looks read no bytes, so bytes on the looks kind are this test's alone, though other
/// tests count reads at the same time.
#[test]
fn a_read_inside_a_counted_read_is_not_counted_again() {
    let before = read_kinds()[LOOKS];
    let inner = counted(LOOKS, 7, || {
        std::thread::sleep(Duration::from_millis(5));
        counted(LOOKS, 5, || 11)
    });
    assert_eq!(inner, 11);
    let after = read_kinds()[LOOKS];
    assert_eq!(after.1 - before.1, 7);
    assert!(after.0 - before.0 >= Duration::from_millis(5));
    // The next read on this thread is counted again.
    counted(LOOKS, 3, || ());
    assert_eq!(read_kinds()[LOOKS].1 - after.1, 3);
}
