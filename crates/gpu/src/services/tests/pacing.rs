use super::*;
use std::sync::Arc;

#[test]
fn monotonic_deadlines_never_compound_slow_frames_and_off_resets() {
    let mut deadline = Deadline::default();
    let now = Duration::from_secs(1);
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

#[test]
fn synthetic_producer_really_waits_then_uncaps() {
    let pacer = Pacer::default();
    pacer.set(HOST_FPS);
    let start = Instant::now();
    for _ in 0..7 {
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
/// late wake on a loaded machine does not fail it. Opt-in: it measures the host's scheduler, and a
/// shared CI runner's median wake was 0.6 ms late (CI run on b89dc94b), so it isn't a default test.
#[test]
#[ignore = "timing: run on a quiet machine with --ignored"]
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
