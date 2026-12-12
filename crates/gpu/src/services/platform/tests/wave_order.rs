use super::asks;

#[test]
fn only_one_puts_the_barrier_after_every_lane_dispatch_back() {
    assert!(asks(Some("1")));
    assert!(asks(Some(" 1\n")));
    assert!(!asks(None));
    assert!(!asks(Some("0")));
    assert!(!asks(Some("")));
    assert!(!asks(Some("yes")));
}
