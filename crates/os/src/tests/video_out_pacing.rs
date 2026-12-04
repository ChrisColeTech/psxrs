//! Flip pacing on a pretend clock: a title that draws a frame in `work`, submits its flip, and
//! waits for the flip's completion before the next frame (as Neptunia's thread 1 does), against
//! vblank ticks every `VBLANK_NANOS`.

use std::time::{Duration, Instant};

use super::Pacer;
use crate::video_out_constants::VBLANK_NANOS;

const PERIOD: Duration = Duration::from_nanos(VBLANK_NANOS);

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// The pacer as it is.
    Now,
    /// Only at a tick whose count is a multiple of `rate + 1` (before S7b).
    Ticks,
    /// One interval measured from the last completion, with no vblank count (S7b to X9-NEP).
    Interval,
}

/// The vblanks ticked by `at` (the ticks are at whole periods from the start).
fn ticked(at: Duration) -> u64 {
    (at.as_nanos() / PERIOD.as_nanos()) as u64
}

/// The completion times of `frames` frames whose work takes `work(frame)`: a flip completes at
/// its submit when due, else at the first due tick.
fn run(rate: i32, frames: usize, work: impl Fn(usize) -> Duration, rule: Rule) -> Vec<Duration> {
    let zero = Instant::now();
    let mut pacer = Pacer::default();
    // The interval rule is the pacer with a vblank count that never moves.
    let count = |vblank: u64| if rule == Rule::Interval { 0 } else { vblank };
    let (mut now, mut done) = (Duration::ZERO, Vec::new());
    for frame in 0..frames {
        let submit = now + work(frame);
        let at_submit =
            rule != Rule::Ticks && pacer.due(rate, zero + submit, count(ticked(submit)));
        let completion = if at_submit {
            pacer.completed(zero + submit, count(ticked(submit)));
            submit
        } else {
            let mut tick = submit.as_nanos().div_ceil(PERIOD.as_nanos()) as u64;
            loop {
                let at = PERIOD * tick as u32;
                let allowed = match rule {
                    Rule::Ticks => tick.is_multiple_of(rate as u64 + 1),
                    _ => pacer.due(rate, zero + at, count(tick)),
                };
                if allowed {
                    pacer.completed(zero + at, count(tick));
                    break at;
                }
                tick += 1;
            }
        };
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
    let new = run(0, 120, work, Rule::Now);
    let old = run(0, 120, work, Rule::Ticks);
    // The first two flips complete at their presents (each in a vblank of its own); from the
    // third on, every flip is on a tick, as with the tick-only rule.
    assert!(
        gaps(&new)[2..].iter().all(|gap| *gap == PERIOD),
        "{:?}",
        gaps(&new)
    );
    assert!(new[2..].iter().all(|at| old.contains(at)), "on the ticks");
    let half = run(1, 60, work, Rule::Now);
    assert!(
        gaps(&half)[2..].iter().all(|gap| *gap == PERIOD * 2),
        "rate 1 is 30 Hz"
    );
}

/// A title at 15 fps (60 ms of work) does not wait for the next vblank: each frame takes its
/// work and nothing more. The tick-only rule added the time to the next tick, half a vblank on
/// average.
#[test]
fn at_15_fps_there_is_no_vblank_wait() {
    let work = |frame: usize| Duration::from_micros(60_000 + (frame as u64 * 3_719) % 5_000);
    let new = run(0, 300, work, Rule::Now);
    let old = run(0, 300, work, Rule::Ticks);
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

/// Neptunia's combat (X9-NEP): frames of 16 ms with every fifth just over a vblank. Measured from
/// the last completion, the frame after each late one was due neither at its present nor at the
/// next tick, and took about 33 ms. Counted in vblanks, it completes at the next tick.
#[test]
fn a_frame_after_a_late_one_waits_for_one_tick_only() {
    let work = |frame: usize| {
        Duration::from_micros(if frame.is_multiple_of(5) {
            17_000
        } else {
            16_000
        })
    };
    let new = run(0, 300, work, Rule::Now);
    let old = run(0, 300, work, Rule::Interval);
    let longest = |done: &[Duration]| gaps(done).into_iter().max().unwrap_or_default();
    assert!(
        longest(&new) <= Duration::from_micros(17_000),
        "{:?}",
        longest(&new)
    );
    assert!(longest(&old) > PERIOD * 19 / 10, "{:?}", longest(&old));
    // Over the run, no more flips than vblanks.
    let last = new.last().copied().unwrap_or_default();
    assert!(new.len() as u64 <= ticked(last) + 1);
}

/// Tetris (X9-NEP): presents on the fps limit's 60.000 Hz grid, without waiting for their flips,
/// against a vblank thread that ticks 0.3 ms after each tick's ideal time. A flip the interval
/// lets complete just before a late tick must not take that tick's vblank too, or the next
/// flip skips a vblank (25 ms frames).
#[test]
fn a_late_tick_costs_no_vblank() {
    let (zero, late) = (Instant::now(), Duration::from_micros(300));
    let mut pacer = Pacer::default();
    let mut done: Vec<Duration> = Vec::new();
    for frame in 1..2_000u32 {
        let present = Duration::from_secs(1) / 60 * frame;
        // The ticks the vblank thread has made by then.
        let vblank = ticked(present.saturating_sub(late));
        let completion = if pacer.due(0, zero + present, vblank) {
            pacer.completed(zero + present, vblank);
            present
        } else {
            let mut tick = vblank + 1;
            while !pacer.due(0, zero + PERIOD * tick as u32, tick) {
                tick += 1;
            }
            pacer.completed(zero + PERIOD * tick as u32, tick);
            PERIOD * tick as u32 + late
        };
        done.push(completion);
    }
    let longest = gaps(&done).into_iter().max().unwrap_or_default();
    assert!(longest < PERIOD * 3 / 2, "{longest:?}");
}

/// Whatever the work, each completion takes vblanks of its own (rate + 1 of them), at rates 0 to
/// 2, and a frame never waits longer than one interval past its submit.
#[test]
fn every_completion_takes_its_own_vblanks() {
    let mut seed = 0x2545_f491_u64;
    let mut sizes = Vec::new();
    for _ in 0..2_000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        sizes.push(Duration::from_micros(1_000 + (seed >> 33) % 70_000));
    }
    for rate in 0..3 {
        let done = run(rate, sizes.len(), |frame| sizes[frame], Rule::Now);
        let interval = Pacer::interval(rate);
        let vblanks = rate as u64 + 1;
        // A completion at a tick is in that tick's vblank; at a present, in the vblanks so far.
        for pair in done.windows(2) {
            assert!(
                ticked(pair[1]) >= ticked(pair[0]) + vblanks,
                "rate {rate}: {pair:?}"
            );
        }
        let mut start = Duration::ZERO;
        for (frame, completion) in done.iter().enumerate() {
            let waited = *completion - (start + sizes[frame]);
            assert!(waited <= interval, "rate {rate}, frame {frame}: {waited:?}");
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
