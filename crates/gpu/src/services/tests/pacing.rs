use super::*;
use std::sync::Arc;

#[test]
fn monotonic_deadlines_never_compound_slow_frames_and_off_resets() {
    let mut deadline = Deadline::default();
    let now = Duration::from_secs(1);
    assert_eq!(deadline.delay(now, HOST_FPS), Duration::ZERO);
    // One frame of slack, then the period.
    assert_eq!(deadline.delay(now, HOST_FPS), Duration::ZERO);
    let wait = deadline.delay(now, HOST_FPS);
    assert!(wait > Duration::from_millis(16) && wait < Duration::from_millis(17));
    assert_eq!(
        deadline.delay(now + Duration::from_secs(2), HOST_FPS),
        Duration::ZERO
    );
    assert_eq!(
        deadline.delay(now + Duration::from_secs(2), 0),
        Duration::ZERO
    );
    assert_eq!(
        deadline.delay(now + Duration::from_secs(2), HOST_FPS),
        Duration::ZERO
    );
}

/// Frames that keep under the limit on average are never held for their jitter (X9-NEP): a
/// 59.94 Hz cadence alternating 16.0 and 17.4 ms waits nothing, while a title at 70 fps is
/// held to 60 on average.
#[test]
fn jitter_under_the_limit_never_waits_and_a_faster_title_is_held() {
    let mut deadline = Deadline::default();
    let mut now = Duration::from_secs(1);
    for frame in 0..600u64 {
        assert_eq!(
            deadline.delay(now, HOST_FPS),
            Duration::ZERO,
            "frame {frame}"
        );
        now += Duration::from_micros(if frame % 2 == 0 { 16_000 } else { 17_366 });
    }
    let (mut deadline, start) = (Deadline::default(), Duration::from_secs(1));
    let mut now = start;
    for _ in 0..600 {
        now += deadline.delay(now, HOST_FPS) + Duration::from_micros(14_286);
    }
    let fps = 600.0 / (now - start).as_secs_f64();
    assert!(fps > 59.0 && fps < 60.5, "{fps}");
}

#[test]
fn synthetic_producer_really_waits_then_uncaps() {
    let pacer = Pacer::default();
    pacer.set(HOST_FPS);
    let start = Instant::now();
    for _ in 0..8 {
        pacer.wait();
    }
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_millis(95), "{elapsed:?}");
    pacer.set(0);
    let start = Instant::now();
    for _ in 0..1000 {
        pacer.wait();
    }
    assert!(start.elapsed() < Duration::from_millis(100));
}

/// Each wait ends at its deadline, not on the millisecond grid of a condition variable's
/// timeout (X9-NEP: those ended up to 1.5 ms late). The median lateness is checked, so one
/// late wake on a loaded machine does not fail it.
#[test]
fn waits_end_at_their_deadlines() {
    let pacer = Pacer::default();
    pacer.set(HOST_FPS);
    pacer.wait();
    let (start, period) = (
        Instant::now(),
        Duration::from_secs_f64(1.0 / f64::from(HOST_FPS)),
    );
    let mut late = Vec::new();
    for frame in 1..=20u32 {
        pacer.wait();
        late.push(start.elapsed().saturating_sub(period * frame));
    }
    late.sort();
    assert!(late[10] < Duration::from_micros(500), "{late:?}");
}

#[test]
fn cancellation_and_setting_change_wake_real_waits() {
    for cancel in [false, true] {
        let pacer = Arc::new(Pacer::default());
        // A long test-only period makes a missing notification observable without busy spinning.
        pacer.set(1);
        pacer.wait();
        let copy = pacer.clone();
        let thread = std::thread::spawn(move || copy.wait());
        std::thread::sleep(Duration::from_millis(20));
        let start = Instant::now();
        if cancel {
            pacer.cancel();
        } else {
            pacer.set(0);
        }
        thread.join().expect("waiter");
        assert!(start.elapsed() < Duration::from_millis(500));
    }
}
