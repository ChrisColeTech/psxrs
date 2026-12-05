use super::*;

const MS: Duration = Duration::from_millis(1);

/// 480 frames at 48 kHz: 10 ms grains.
fn queue(depth: u32) -> Queue {
    Queue::new(depth, 480, 48_000)
}

#[test]
fn a_blocking_push_leaves_a_slot_free_and_waits_for_the_grain_playing() {
    let mut queue = queue(4);
    for _ in 0..3 {
        assert_eq!(queue.push(Duration::ZERO, true), Ok(()));
    }
    assert_eq!(
        queue.push(Duration::ZERO, true),
        Err(10 * MS),
        "one grain to play out"
    );
    assert_eq!(queue.push(4 * MS, true), Err(6 * MS));
    assert_eq!(queue.push(10 * MS, true), Ok(()), "a grain played");
    assert_eq!(queue.level(10 * MS), 3);
}

#[test]
fn a_non_blocking_push_fills_the_queue_then_is_refused() {
    let mut queue = queue(2);
    assert_eq!(queue.push(Duration::ZERO, false), Ok(()));
    assert_eq!(queue.push(Duration::ZERO, false), Ok(()));
    assert!(queue.push(Duration::ZERO, false).is_err());
}

#[test]
fn the_queue_drains_at_the_grain_rate_and_restarts_when_empty() {
    let mut queue = queue(4);
    for _ in 0..3 {
        assert_eq!(queue.push(Duration::ZERO, false), Ok(()));
    }
    assert_eq!(queue.level(25 * MS), 1);
    assert_eq!(queue.level(100 * MS), 0);
    assert_eq!(queue.push(100 * MS, false), Ok(()));
    assert_eq!(queue.level(109 * MS), 1, "the new grain started at 100 ms");
}

#[test]
fn a_depth_of_one_still_lets_a_blocking_push_through() {
    let mut queue = queue(1);
    assert_eq!(queue.push(Duration::ZERO, true), Ok(()));
    assert_eq!(queue.push(Duration::ZERO, true), Err(10 * MS));
}
