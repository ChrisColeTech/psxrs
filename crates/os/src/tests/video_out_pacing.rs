//! Flip pacing on a pretend clock: a title that draws a frame in `work`, submits its flip, and
//! waits for the flip's completion before the next frame (as Neptunia's thread 1 does), against
//! vblank ticks every `VBLANK_NANOS`.

use std::time::{Duration, Instant};

use super::Pacer;
use crate::video_out_constants::VBLANK_NANOS;

const PERIOD: Duration = Duration::from_nanos(VBLANK_NANOS);

/// The completion times of `frames` frames whose work takes `work(frame)`: a flip completes at
/// its submit when due, else at the first due tick. `old` instead uses the rule this replaced
/// (only at a tick whose count is a multiple of `rate + 1`).
fn run(rate: i32, frames: usize, work: impl Fn(usize) -> Duration, old: bool) -> Vec<Duration> {
    let zero = Instant::now();
    let mut pacer = Pacer::default();
    let (mut now, mut done) = (Duration::ZERO, Vec::new());
    for frame in 0..frames {
        let submit = now + work(frame);
        let at_submit = !old && pacer.due(rate, zero + submit);
        let completion = if at_submit {
            submit
        } else {
            // The ticks are at whole periods from the start; the first one at or after submit.
            let mut tick = submit.as_nanos().div_ceil(PERIOD.as_nanos()) as u32;
            loop {
                let at = PERIOD * tick;
                let allowed = match old {
                    true => tick.is_multiple_of(rate as u32 + 1),
                    false => pacer.due(rate, zero + at),
                };
                if allowed {
                    break at;
                }
                tick += 1;
            }
        };
        pacer.completed(zero + completion);
        done.push(completion);
        now = completion;
    }
    done
}

fn gaps(done: &[Duration]) -> Vec<Duration> {
    done.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// A title that keeps up (10 ms of work a frame) flips at every vblank, exactly as before.
#[test]
fn at_60_fps_the_cadence_is_the_vblanks() {
    let work = |_| Duration::from_millis(10);
    let new = run(0, 120, work, false);
    let old = run(0, 120, work, true);
    assert!(
        gaps(&new)[1..].iter().all(|gap| *gap == PERIOD),
        "{:?}",
        gaps(&new)
    );
    assert_eq!(
        new[1..],
        old[1..],
        "the same ticks once the first flip is in step"
    );
    let half = run(1, 60, work, false);
    assert!(
        gaps(&half)[1..].iter().all(|gap| *gap == PERIOD * 2),
        "rate 1 is 30 Hz"
    );
}

/// A title at 15 fps (60 ms of work) no longer waits for the next vblank: each frame takes its
/// work and nothing more. The old rule added the time to the next tick, half a vblank on
/// average.
#[test]
fn at_15_fps_there_is_no_vblank_wait() {
    let work = |frame: usize| Duration::from_micros(60_000 + (frame as u64 * 3_719) % 5_000);
    let new = run(0, 300, work, false);
    let old = run(0, 300, work, true);
    for (frame, gap) in gaps(&new).iter().enumerate() {
        assert_eq!(*gap, work(frame + 1), "frame {frame}");
    }
    let waited: Duration = gaps(&old)
        .iter()
        .enumerate()
        .map(|(f, g)| *g - work(f + 1))
        .sum();
    let mean = waited / 299;
    assert!(
        mean > PERIOD / 4 && mean < PERIOD,
        "the old rule waited {mean:?} a frame"
    );
}

/// Whatever the work, two completions are never closer than the flip rate allows, at rates 0
/// to 2, and a frame never waits longer than one interval past its submit.
#[test]
fn completions_are_never_closer_than_the_flip_rate() {
    let mut seed = 0x2545_f491_u64;
    let mut sizes = Vec::new();
    for _ in 0..2_000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        sizes.push(Duration::from_micros(1_000 + (seed >> 33) % 70_000));
    }
    for rate in 0..3 {
        let done = run(rate, sizes.len(), |frame| sizes[frame], false);
        let interval = Pacer::interval(rate);
        assert!(
            gaps(&done).iter().all(|gap| *gap >= interval),
            "rate {rate}"
        );
        let mut start = Duration::ZERO;
        for (frame, completion) in done.iter().enumerate() {
            let waited = *completion - (start + sizes[frame]);
            assert!(
                waited <= interval + PERIOD,
                "rate {rate}, frame {frame}: {waited:?}"
            );
            start = *completion;
        }
    }
}

#[test]
fn the_interval_is_rate_plus_one_vblanks() {
    assert_eq!(Pacer::interval(0), PERIOD);
    assert_eq!(Pacer::interval(1), PERIOD * 2);
    assert_eq!(Pacer::interval(2), PERIOD * 3);
    assert_eq!(Pacer::interval(-1), PERIOD, "a negative rate is 0");
}
