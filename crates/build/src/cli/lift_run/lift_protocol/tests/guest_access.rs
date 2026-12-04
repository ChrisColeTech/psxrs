use super::{WINDOW_SIZE, inside};

#[test]
fn only_ranges_inside_the_window_are_accessed() {
    assert!(inside("read", 0, 8).is_ok());
    assert!(inside("read", WINDOW_SIZE - 8, 8).is_ok());
    assert!(inside("read", WINDOW_SIZE - 7, 8).is_err());
    // base + this address would wrap to just below the window
    assert!(inside("write", u64::MAX - 0xf, 8).is_err());
    let error = inside("write", u64::MAX, 8).expect_err("wraps").to_string();
    assert!(error.contains("write") && error.contains("0xffffffffffffffff+0x8"));
}
