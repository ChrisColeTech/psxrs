use std::time::Duration;

use super::{Port, PortUse};

const RATE: u32 = 48_000;
/// 480 frames: 10 ms.
const FRAMES: u64 = 480;

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

/// A device fed on time, on a pretend clock: no underrun, the queue never empty after the
/// first buffer, and drift zero while the device plays exactly what the clock says.
#[test]
fn a_device_fed_on_time_has_no_underrun_and_no_drift() {
    let mut port = Port::new(3, RATE);
    for buffer in 0..600 {
        // Two buffers wait from the third on; the device has played everything up to now.
        let now = ms(10 * buffer);
        port.given(now, buffer.min(2) as usize, Some(FRAMES * buffer));
    }
    let used = port.take();
    let wanted = PortUse {
        device: 3,
        buffers: 600,
        underruns: 0,
        underruns_total: 0,
        depth_max: 2,
        depth_sum: 1 + 2 * 598,
        drift: Some(0),
        drift_min: Some(0),
        drift_max: Some(0),
        closed: false,
    };
    assert_eq!(used, wanted);
}

/// A guest 25 ms late once: the device ran dry, the gap is one underrun, and the 15 ms it
/// played nothing stays as drift from then on, across intervals.
#[test]
fn a_gap_is_an_underrun_and_stays_as_drift() {
    let mut port = Port::new(1, RATE);
    port.given(ms(0), 0, Some(0));
    port.given(ms(10), 1, Some(FRAMES));
    // Due at 20 ms, came at 35: the device stopped at 20 ms, having played two buffers.
    port.given(ms(35), 0, Some(2 * FRAMES));
    let first = port.take();
    assert_eq!((first.buffers, first.underruns), (3, 1));
    assert_eq!(first.drift, Some(-15_000));
    assert_eq!((first.drift_min, first.drift_max), (Some(-15_000), Some(0)));
    // The device plays on from 35 ms; on time again from here.
    port.given(ms(45), 1, Some(3 * FRAMES));
    let second = port.take();
    assert_eq!((second.underruns, second.underruns_total), (0, 1));
    assert_eq!(
        second.drift_min,
        Some(-15_000),
        "the range is the interval's"
    );
    assert_eq!(second.depth_max, 1);
}

/// A device whose clock runs 0.1% fast drifts by 1 ms a second; one that reports no position
/// has no drift, and its counts still add up.
#[test]
fn a_fast_device_clock_drifts_and_a_silent_position_reports_none() {
    let mut fast = Port::new(2, RATE);
    fast.given(Duration::ZERO, 0, Some(0));
    fast.given(Duration::from_secs(600), 2, Some(48_048 * 600));
    assert_eq!(fast.take().drift, Some(600_000));
    let mut unknown = Port::new(4, RATE);
    unknown.given(Duration::ZERO, 0, None);
    unknown.given(ms(10), 0, None);
    let used = unknown.take();
    assert_eq!((used.buffers, used.underruns, used.drift), (2, 1, None));
}

/// A closed device is reported once with what it did, marked closed.
#[test]
fn a_closed_device_says_so() {
    let mut port = Port::new(5, RATE);
    port.given(Duration::ZERO, 0, Some(0));
    port.close();
    assert!(port.closed());
    let used = port.take();
    assert!(used.closed && used.buffers == 1);
}
