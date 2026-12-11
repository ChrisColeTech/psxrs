#![allow(clippy::expect_used)]

use super::host;
use crate::av_player::{OpenError, StreamKind};

const RATE: u32 = 8_000;
const COUNT: usize = 800;

/// A 16-bit mono 8 kHz WAV of `COUNT` samples of a 440 Hz tone, the canonical lossless fixture.
fn wav() -> Vec<u8> {
    let data: Vec<u8> = (0..COUNT)
        .flat_map(|index| {
            let time = index as f64 / f64::from(RATE);
            let sample = (time * 440.0 * std::f64::consts::TAU).sin() * 12_000.0;
            (sample as i16).to_le_bytes()
        })
        .collect();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36u32 + data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // one channel
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 2).to_le_bytes()); // byte rate
    bytes.extend_from_slice(&2u16.to_le_bytes()); // block align
    bytes.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&data);
    bytes
}

/// A file the host's decoder does not read is refused by name, not silently skipped.
#[test]
fn an_unreadable_container_is_refused_by_name() {
    let bytes = b"this is not a movie at all".to_vec();
    assert!(matches!(host().open(bytes), Err(OpenError::Unsupported(_))));
}

/// A WAV (one linear-PCM stream) demuxes and "decodes" through AVFoundation end to end: the
/// stream is one audio stream at the file's rate, and the samples come back unchanged.
#[test]
fn a_wav_decodes_its_audio_through_avfoundation() {
    let mut decoder = host().open(wav()).expect("open");
    assert_eq!(decoder.streams().len(), 1);
    let stream = decoder.streams()[0];
    assert_eq!(stream.kind, StreamKind::Audio);
    assert_eq!(stream.channels, 1);
    assert_eq!(stream.sample_rate, RATE);
    decoder.select(0).expect("select");
    let mut samples = Vec::new();
    while let Some(block) = decoder.audio(0).expect("audio") {
        samples.extend_from_slice(&block.samples);
    }
    let expected: Vec<i16> = (0..COUNT)
        .map(|index| {
            let time = index as f64 / f64::from(RATE);
            (time * 440.0 * std::f64::consts::TAU).sin() * 12_000.0
        })
        .map(|sample| sample as i16)
        .collect();
    assert_eq!(samples.len(), COUNT);
    assert_eq!(samples, expected);
    let end = decoder.audio(0).expect("audio");
    assert!(end.is_none());
}
