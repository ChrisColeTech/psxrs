use std::time::Duration;

use super::{Pace, depth};

/// The most a computed time may differ from the exact one: each end is rounded down to 1 ns.
const TOLERANCE: f64 = 2e-9;

/// Writes `count` buffers one after another on a pretend clock whose waits end `late` after
/// they should: when the last write returned.
fn play(rate: u64, frames: usize, count: usize, late: Duration) -> Duration {
    let mut pace = Pace::new(rate);
    let mut now = Duration::ZERO;
    for _ in 0..count {
        if let Some(room) = pace.queue(now, frames) {
            assert!(room > now, "a wait is for a buffer that still plays");
            now = room + late;
        }
        assert!(pace.waiting(now) <= depth(frames));
    }
    now
}

/// Whatever the rate and the length, writing takes the sound's length less what may wait.
#[test]
fn buffers_are_taken_at_the_rate_they_would_play() {
    for rate in [48_000u64, 44_100, 32_000, 24_000] {
        for frames in [256usize, 512, 768, 1024, 2048, 4096] {
            let count = rate as usize * 20 / frames;
            let took = play(rate, frames, count, Duration::ZERO).as_secs_f64();
            let wanted = ((count - depth(frames)) * frames) as f64 / rate as f64;
            assert!(
                (took - wanted).abs() < TOLERANCE,
                "{rate} Hz, {frames} frames: {took} s, not {wanted}"
            );
        }
    }
}

/// Every wake-up 3 ms late: the end is one wake-up late, not all of them.
#[test]
fn late_wake_ups_do_not_add_up() {
    let late = Duration::from_millis(3);
    for frames in [256, 1024, 2048] {
        let exact = play(48_000, frames, 2_000, Duration::ZERO);
        assert_eq!(play(48_000, frames, 2_000, late), exact + late);
    }
}

/// The first buffers go straight in, as many as may wait; the next waits for the first's end.
#[test]
fn a_write_returns_at_once_while_there_is_room() {
    for frames in [256, 1024, 2048] {
        let mut pace = Pace::new(48_000);
        for _ in 0..depth(frames) {
            assert_eq!(pace.queue(Duration::ZERO, frames), None);
        }
        let first = Duration::from_nanos(frames as u64 * 1_000_000_000 / 48_000);
        assert_eq!(pace.queue(Duration::ZERO, frames), Some(first));
    }
}

/// A stream that has run empty starts again from the next buffer: the pause is not made up.
#[test]
fn an_empty_stream_starts_again_at_the_next_buffer() {
    let mut pace = Pace::new(48_000);
    assert_eq!(pace.queue(Duration::ZERO, 480), None);
    let later = Duration::from_secs(5);
    assert_eq!(pace.waiting(Duration::from_millis(9)), 1);
    assert_eq!(pace.waiting(Duration::from_millis(10)), 0, "ended at 10 ms");
    for _ in 0..depth(480) {
        assert_eq!(pace.queue(later, 480), None);
    }
    let room = pace.queue(later, 480);
    assert_eq!(room, Some(later + Duration::from_millis(10)));
}
