#![allow(clippy::expect_used)]

use std::time::Instant;

use super::{depth, host};

const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;

/// About 43 ms may wait, in however many buffers that is, and never fewer than two buffers.
#[test]
fn short_buffers_may_wait_in_larger_numbers() {
    let depths = [256, 512, 1024, 2048, 4096, 0].map(depth);
    assert_eq!(depths, [8, 4, 2, 2, 2, 2048]);
}

/// Opt-in (`PSXRS_AUDIO=1`; it needs an audio device and plays silence): buffers of every
/// length a port may have are taken at the rate they play, the shortest (5.3 ms) too. Slower
/// would be gaps in a title's sound.
#[test]
fn short_buffers_are_taken_at_their_real_rate() {
    if std::env::var_os("PSXRS_AUDIO").is_none() {
        return;
    }
    let mut slow = Vec::new();
    for frames in [256u32, 512, 1024, 2048] {
        let mut sink = host().open(RATE, CHANNELS).expect("device");
        let samples = vec![0i16; frames as usize * usize::from(CHANNELS)];
        let buffers = RATE * 2 / frames;
        let start = Instant::now();
        for _ in 0..buffers {
            sink.write(&samples).expect("write");
        }
        let took = start.elapsed().as_secs_f64();
        let audio = f64::from(buffers * frames) / f64::from(RATE);
        println!("{frames} frames: {audio:.2} s of audio taken in {took:.2} s");
        if !(audio * 0.9..audio * 1.1).contains(&took) {
            slow.push(frames);
        }
    }
    assert!(slow.is_empty(), "not taken at their rate: {slow:?} frames");
}
