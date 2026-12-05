//! `sceAcm_FFT` in GTA VI's shape (512 points, flags 1, floats in): the records accounted and
//! cleared, nothing transformed until the batch starts, then each output the transform of its
//! input's 256 floats; the checks and their codes; forms no title uses stop by name.

use super::super::Acm;
use super::super::dsp::{Transforms, decode};
use super::{BUFFER, Fixture, INFO};

const INPUTS: u64 = 0x200;
const OUTPUTS: u64 = 0x240;
const SAMPLES: u64 = 0x4000;
const BINS: u64 = 0x8000;

fn ramp(seed: f32) -> Vec<f32> {
    (0..256)
        .map(|index| ((index as f32) * seed).sin())
        .collect()
}

fn fft(fixture: &Fixture, integers: [u64; 6], outputs: u64, flags: u64) -> u64 {
    fixture.call(Acm::fft, &integers, &[outputs, flags])
}

fn shaped(fixture: &Fixture, flags: u64) -> u64 {
    fft(fixture, [INFO, 512, 2, 0, INPUTS, 0], OUTPUTS, flags)
}

#[test]
fn transforms_run_when_the_batch_starts() {
    let fixture = Fixture::new(0x400);
    fixture.put_words(INPUTS, &[SAMPLES, SAMPLES + 0x400]);
    fixture.put_words(OUTPUTS, &[BINS, BINS + 0x800]);
    fixture.put_floats(SAMPLES, &ramp(0.1));
    fixture.put_floats(SAMPLES + 0x400, &ramp(0.37));
    fixture.put(BUFFER, &[0xaa; 0x400]);
    assert_eq!(shaped(&fixture, 1), 0);
    assert_eq!(
        fixture.word(INFO + 8),
        16 + 2 * 56,
        "a header and two transforms"
    );
    assert!(fixture.bytes(BUFFER, 128).iter().all(|byte| *byte == 0));
    assert_eq!(fixture.bytes(BUFFER + 128, 1), [0xaa]);
    assert!(
        fixture.bytes(BINS, 0x1000).iter().all(|byte| *byte == 0),
        "not yet"
    );
    assert_eq!(fixture.start(), 0);
    let mut transforms = Transforms::default();
    for (index, seed) in [0.1, 0.37].into_iter().enumerate() {
        let at = BINS + 0x800 * index as u64;
        let bins = decode(0, &fixture.bytes(at, 256 * 8));
        assert_eq!(bins, transforms.forward(512, &ramp(seed)), "output {index}");
    }
}

#[test]
fn half_float_bins_and_a_rebuilt_buffer() {
    let fixture = Fixture::new(0x400);
    fixture.put_words(INPUTS, &[SAMPLES, SAMPLES + 0x400]);
    fixture.put_words(OUTPUTS, &[BINS, BINS + 0x800]);
    fixture.put_floats(SAMPLES, &ramp(0.2));
    let integers = [INFO, 512, 2, 0, INPUTS, 1];
    assert_eq!(
        fft(&fixture, integers, OUTPUTS, 9),
        0,
        "no header, half bins"
    );
    fixture.reset(0x400);
    fixture.put_words(INPUTS, &[SAMPLES + 0x400, SAMPLES]);
    fixture.put_words(OUTPUTS, &[BINS + 0x1000, BINS + 0x800]);
    assert_eq!(
        fft(&fixture, integers, OUTPUTS, 9),
        0,
        "the buffer built again"
    );
    assert_eq!(fixture.start(), 0);
    let bins = decode(1, &fixture.bytes(BINS + 0x800, 256 * 4));
    let expected = Transforms::default().forward(512, &ramp(0.2));
    for (got, want) in bins.iter().zip(&expected) {
        let tolerance = 1e-3 * (1.0 + want.0.abs().max(want.1.abs()));
        assert!((got.0 - want.0).abs() < tolerance && (got.1 - want.1).abs() < tolerance);
    }
    let first = fixture.bytes(BINS, 0x400);
    assert!(
        first.iter().all(|byte| *byte == 0),
        "the first build's job went"
    );
}

#[test]
fn the_checks_and_their_codes() {
    let fixture = Fixture::new(0x40);
    fixture.put_words(INPUTS, &[SAMPLES, SAMPLES + 0x400]);
    fixture.put_words(OUTPUTS, &[BINS, BINS + 0x800]);
    let code = |integers, outputs, flags| fft(&fixture, integers, outputs, flags);
    assert_eq!(
        code([0, 512, 2, 0, INPUTS, 0], OUTPUTS, 1),
        0x8194_0006,
        "no batch"
    );
    assert_eq!(
        code([INFO, 512, 0, 0, INPUTS, 0], OUTPUTS, 1),
        0x8194_0006,
        "none"
    );
    assert_eq!(
        code([INFO, 512, 2, 0, INPUTS, 0], 0, 1),
        0x8194_0006,
        "no outputs"
    );
    assert_eq!(
        code([INFO, 384, 2, 0, INPUTS, 0], OUTPUTS, 1),
        0x8194_0006,
        "a size"
    );
    assert_eq!(
        code([INFO, 512, 2, 2, INPUTS, 0], OUTPUTS, 1),
        0x8194_0006,
        "a format"
    );
    assert_eq!(
        code([INFO, 512, 2, 0, INPUTS, 0], OUTPUTS, 3),
        0x8194_0006,
        "flags 3"
    );
    assert_eq!(
        code([INFO, 2048, 2, 0, INPUTS, 0], OUTPUTS, 0),
        0x8194_0006,
        "complex 2048"
    );
    assert_eq!(
        code([INFO, 512, 2, 0, INPUTS, 0], OUTPUTS, 1),
        0x8194_0009,
        "64 bytes"
    );
    fixture.reset(0x400);
    fixture.put_words(OUTPUTS, &[BINS + 8, BINS]);
    assert_eq!(
        code([INFO, 512, 2, 0, INPUTS, 0], OUTPUTS, 1),
        0x8194_000a,
        "aligned"
    );
    fixture.put_words(INPUTS, &[0, SAMPLES]);
    assert_eq!(
        code([INFO, 512, 2, 0, INPUTS, 0], OUTPUTS, 1),
        0x8194_0006,
        "null input"
    );
    assert_eq!(fixture.word(INFO + 8), 0, "nothing accounted");
    for (flags, in_format) in [(0, 0), (5, 0), (0x11, 0), (1, 1)] {
        let integers = [INFO, 512, 2, in_format, INPUTS, 0];
        let stopped = fixture.try_call(Acm::fft, &integers, &[OUTPUTS, flags]);
        assert!(stopped.is_err(), "flags {flags}, input format {in_format}");
    }
}
