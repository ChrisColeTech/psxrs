use std::time::Duration;

use super::super::port_use::{Port, PortUse};
use super::{Pace, depth};

/// The silent sink's own pacing, on a pretend clock, measured as `SilentSink::given` measures
/// it: a guest that writes as soon as each write returns, `late` after it on every `every`-th
/// buffer. The port's use after `seconds` of sound.
fn measured(frames: usize, seconds: u64, late: Duration, every: usize) -> PortUse {
    let (mut pace, mut port) = (Pace::new(48_000), Port::new(1, 48_000));
    let mut now = Duration::ZERO;
    for buffer in 0..(48_000 * seconds as usize / frames) {
        if every != 0 && buffer % every == every - 1 {
            now += late;
        }
        port.given(now, pace.waiting(now), Some(pace.played(now)));
        if let Some(room) = pace.queue(now, frames) {
            now = now.max(room);
        }
    }
    port.take()
}

/// 600 s of a guest on time: no underrun and no drift past the rounding of a frame, with the
/// queue as deep as the device rule allows.
#[test]
fn a_guest_on_time_has_no_underrun_and_no_drift_over_ten_minutes() {
    for frames in [256, 1024, 2048] {
        let used = measured(frames, 600, Duration::ZERO, 0);
        assert_eq!(used.underruns, 0, "{frames} frames");
        assert_eq!(used.depth_max, depth(frames) as u64);
        let (least, most) = (used.drift_min.unwrap(), used.drift_max.unwrap());
        assert!(
            least >= -21 && most <= 0,
            "{frames}: drift {least}..{most} us"
        );
    }
}

/// A guest 100 ms late every 1,000 buffers runs the queue dry each time: each is an underrun,
/// and the gaps (100 ms less the 42.7 ms queued) add up as drift.
#[test]
fn a_late_guest_underruns_and_drifts_by_its_gaps() {
    let used = measured(1024, 600, Duration::from_millis(100), 1_000);
    let gaps = 28_125 / 1_000;
    assert_eq!(used.underruns, gaps);
    let gap = 100_000 - 2 * 1024 * 1_000_000 / 48_000;
    let drift = used.drift.unwrap();
    assert!((drift + gaps as i64 * gap).abs() < 100, "drift {drift} us");
}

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
