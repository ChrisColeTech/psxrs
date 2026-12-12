use super::summary;

#[test]
fn a_device_at_its_top_state_reads_all_of_its_time_there() {
    let line = summary(&[50, 0, 0, 0, 150]).expect("a window");
    assert!(line.contains("active 75%"), "{line}");
    assert!(line.contains("mean state 4.0 of 4"), "{line}");
    assert!(line.contains("at the top 100%"), "{line}");
    assert!(line.contains("lower half 0%"), "{line}");
}

#[test]
fn a_device_held_at_its_slowest_state_reads_the_lower_half() {
    let line = summary(&[0, 90, 10, 0, 0]).expect("a window");
    assert!(line.contains("active 100%"), "{line}");
    assert!(line.contains("mean state 1.1 of 4"), "{line}");
    assert!(line.contains("at the top 0%"), "{line}");
    assert!(line.contains("lower half 100%"), "{line}");
}

#[test]
fn an_empty_window_is_no_line() {
    assert_eq!(summary(&[0, 0, 0]), None);
    assert_eq!(summary(&[5]), None);
}
