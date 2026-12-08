#![allow(clippy::expect_used)]

use super::ffi::pcm_format;
use super::{audio_output_present, host};

const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;

/// The queue is opened on the reference 16-bit interleaved PCM layout: `kAudioFormatLinearPCM`
/// ('lpcm'), packed + signed-integer flags (little-endian), two bytes a channel.
#[test]
fn the_pcm_format_matches_the_reference() {
    let format = pcm_format(RATE, CHANNELS);
    assert_eq!(format.format_id, u32::from_be_bytes(*b"lpcm"));
    assert_eq!(format.format_flags, 0x8 | 0x4);
    assert_eq!(format.bits_per_channel, 16);
    assert_eq!(format.channels_per_frame, 2);
    assert_eq!(format.bytes_per_frame, 4);
    assert_eq!(format.bytes_per_packet, 4);
    assert_eq!(format.frames_per_packet, 1);
    assert_eq!(format.sample_rate, 48_000.0);
}

/// The device query answers either way without erroring: this machine has one, another may not.
#[test]
fn the_device_query_reports_a_boolean() {
    let _ = audio_output_present();
}

/// Opt-in (`PSXRS_AUDIO=1`; it needs a device and plays a tone): one second of a 440 Hz tone is
/// written as 47 buffers of 1024 frames and taken at the rate the device plays, so the calls last
/// about as long as the sound (`sceAudioOutOutput` is what paces a title's audio).
#[test]
fn a_tone_plays_at_its_real_rate_when_enabled() {
    if std::env::var_os("PSXRS_AUDIO").is_none() {
        return;
    }
    let frames = 1024usize;
    let buffers = 47usize;
    let mut sink = host().open(RATE, CHANNELS).expect("device");
    let mut tone = vec![0i16; frames * usize::from(CHANNELS)];
    let started = std::time::Instant::now();
    for buffer in 0..buffers {
        for (frame, sample) in tone.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let time = (buffer * frames + frame) as f64 / f64::from(RATE);
            let value = (time * 440.0 * std::f64::consts::TAU).sin() * 8_000.0;
            sample.fill(value as i16);
        }
        sink.write(&tone).expect("write");
    }
    let elapsed = started.elapsed().as_secs_f64();
    let audio = (buffers as f64) * (frames as f64) / f64::from(RATE);
    println!("played {audio:.3} s of audio in {elapsed:.3} s of calls");
    // Two buffers may still wait in the device, so the calls end up to two buffers early.
    assert!(
        elapsed > audio * 0.85 && elapsed < audio * 1.5,
        "output is not paced by the device: {elapsed:.3} s for {audio:.3} s"
    );
}
