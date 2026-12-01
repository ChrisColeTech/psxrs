//! A tone through the real audio path: the HLE, the conversion and this machine's default
//! device. Opt-in with `PSXRS_AUDIO=1` (it makes sound and needs an audio device). One second
//! of a 440 Hz stereo tone is played as 47 buffers of 1024 frames; the calls must take about
//! as long as the audio lasts, because `sceAudioOutOutput` is what paces a title's audio.
#![allow(clippy::expect_used)]

mod support;

use std::time::Instant;

use support::{fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libSceAudioOut";
const FRAMES: usize = 1024;
const BUFFERS: usize = 47;
const RATE: f64 = 48_000.0;
const BUFFER: u64 = 0x1000;

#[test]
fn a_tone_plays_through_the_default_device_at_its_real_rate_when_enabled() {
    if std::env::var_os("PSXRS_AUDIO").is_none() {
        return;
    }
    let registry = fixture_registry();
    let memory = fixture_memory(FRAMES * 4);
    assert_eq!(query(&registry, LIBRARY, "JfEPXVxhFqA", vec![], &memory), 0);
    // sceAudioOutOpen(user, main, 0, 1024 frames, 48000 Hz, S16 stereo).
    let open = vec![0x1000_0000, 0, 0, FRAMES as u64, 48_000, 1];
    let handle = query(&registry, LIBRARY, "ekNvsT22rsY", open, &memory);
    assert_eq!(handle, 1);
    let started = Instant::now();
    for buffer in 0..BUFFERS {
        {
            let mut bytes = memory.lock().expect("memory");
            for frame in 0..FRAMES {
                let time = (buffer * FRAMES + frame) as f64 / RATE;
                let sample = ((time * 440.0 * std::f64::consts::TAU).sin() * 8000.0) as i16;
                bytes[frame * 4..frame * 4 + 2].copy_from_slice(&sample.to_le_bytes());
                bytes[frame * 4 + 2..frame * 4 + 4].copy_from_slice(&sample.to_le_bytes());
            }
        }
        let sent = query(
            &registry,
            LIBRARY,
            "QOQtbeDqsT4",
            vec![handle, BUFFER],
            &memory,
        );
        assert_eq!(sent, 2 * FRAMES as u64);
    }
    let elapsed = started.elapsed().as_secs_f64();
    assert_eq!(
        query(&registry, LIBRARY, "s1--uE9mBFw", vec![handle], &memory),
        0
    );
    let audio = (BUFFERS * FRAMES) as f64 / RATE;
    println!("played {audio:.3} s of audio in {elapsed:.3} s of calls");
    // Two buffers may wait in the device, so the calls end up to two buffers early.
    assert!(
        elapsed > audio * 0.85 && elapsed < audio * 1.5,
        "output is not paced by the device: {elapsed:.3} s for {audio:.3} s"
    );
}
