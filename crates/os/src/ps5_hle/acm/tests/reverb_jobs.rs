//! `sceAcm_ConvReverb_SharedInput` laid out as GTA VI lays it out (one filter built by
//! `sceAcm_FFT` from a response, one channel, a 24-byte output): block after block the output
//! buffer holds the gain times the linear convolution of the input stream with the response;
//! the ring advances as the console's library advances it; the checks and their codes.

use super::super::Acm;
use super::super::run::routes;
use super::{Fixture, INFO};

const BLOCK: usize = 128;
const RESPONSE: usize = 200;
const IR: u64 = 0x10000;
const FILTER: u64 = 0x12000;
const RING: u64 = 0x14000;
const SOURCE: u64 = 0x16000;
const OVERLAP: u64 = 0x17000;
const OUTPUT: u64 = 0x17400;
const INPUT: u64 = 0x300;
const FILTER_AT: u64 = 0x340;
const OUTPUT_AT: u64 = 0x380;
const LISTS: u64 = 0x3c0;
const FILTERS: u64 = 0x3e8;
const OUTPUTS: u64 = 0x3f0;
const GAINS: u64 = 0x3f8;

fn wave(count: usize, seed: f32) -> Vec<f32> {
    (0..count)
        .map(|index| (index as f32 * seed).sin() * (-(index as f32) / 90.0).exp())
        .collect()
}

/// The structures, and the response's two filter blocks transformed through a batch.
fn laid_out() -> Fixture {
    let fixture = Fixture::new(0x2000);
    fixture.put_floats(IR, &wave(RESPONSE, 0.7));
    fixture.put_words(0x440, &[IR, IR + 4 * BLOCK as u64]);
    fixture.put_words(0x460, &[FILTER, FILTER + 8 * BLOCK as u64]);
    let built = fixture.call(Acm::fft, &[INFO, 256, 2, 0, 0x440, 0], &[0x460, 1]);
    assert_eq!(built, 0);
    assert_eq!(fixture.start(), 0);
    fixture.put_u32s(INPUT, &[128, 3, 1, 0, 0, 0]);
    fixture.put_words(INPUT + 0x18, &[LISTS, LISTS + 8]);
    fixture.put_u32s(FILTER_AT, &[128, 2, 1, 0]);
    fixture.put_words(FILTER_AT + 0x10, &[0, LISTS + 0x10]);
    fixture.put_u32s(OUTPUT_AT, &[128, 1]);
    fixture.put_words(OUTPUT_AT + 8, &[LISTS + 0x18, LISTS + 0x20]);
    fixture.put_words(LISTS, &[0x400, SOURCE, 0x410, OVERLAP, OUTPUT]);
    fixture.put_words(0x400, &[RING, 0, FILTER, 0]);
    fixture.put_words(FILTERS, &[FILTER_AT, OUTPUT_AT]);
    fixture.put_floats(GAINS, &[0.5]);
    fixture
}

fn reverb(fixture: &Fixture, mode: u64) -> u64 {
    let integers = [INFO, mode, INPUT, 1, FILTERS, GAINS];
    fixture.call(Acm::conv_reverb_shared_input, &integers, &[OUTPUTS])
}

#[test]
fn each_block_is_the_gain_times_the_running_convolution() {
    let fixture = laid_out();
    let input = wave(5 * BLOCK, 0.31);
    let response = wave(RESPONSE, 0.7);
    let rings = [(2, 1), (1, 2), (0, 3), (2, 3), (1, 3)];
    for (index, (newest, available)) in rings.into_iter().enumerate() {
        fixture.reset(0x2000);
        fixture.put_floats(SOURCE, &input[index * BLOCK..(index + 1) * BLOCK]);
        assert_eq!(reverb(&fixture, 1), 0, "block {index}");
        let ring = fixture.bytes(INPUT + 0x10, 8);
        assert_eq!(ring, [newest, 0, 0, 0, available, 0, 0, 0], "block {index}");
        assert_eq!(
            fixture.word(INFO + 8),
            72 + 8 + 40,
            "a transform, a header, a record"
        );
        assert_eq!(
            fixture.word(INFO + 16),
            0x2000 - 0x280,
            "a descriptor at the end"
        );
        assert_eq!(fixture.start(), 0);
        let got = fixture.floats(OUTPUT, BLOCK);
        for (offset, value) in got.iter().enumerate() {
            let at = index * BLOCK + offset;
            let expected: f32 = (0..=at)
                .filter(|lag| *lag < RESPONSE)
                .map(|lag| input[at - lag] * response[lag])
                .sum::<f32>()
                * 0.5;
            assert!(
                (value - expected).abs() < 2e-4,
                "block {index}, sample {offset}"
            );
        }
    }
}

#[test]
fn the_checks_and_their_codes() {
    let fixture = laid_out();
    assert_eq!(reverb(&fixture, 2), 0x8194_0006, "mode 2");
    fixture.put_u32s(OUTPUT_AT + 4, &[2]);
    assert_eq!(
        reverb(&fixture, 1),
        0x8194_0006,
        "two output channels for one"
    );
    fixture.put_u32s(OUTPUT_AT + 4, &[1]);
    fixture.put_words(LISTS + 0x20, &[OUTPUT + 4]);
    assert_eq!(reverb(&fixture, 1), 0x8194_000a, "an unaligned output");
    fixture.put_words(LISTS + 0x20, &[OUTPUT]);
    fixture.reset(0x200);
    assert_eq!(
        reverb(&fixture, 1),
        0x8194_0009,
        "no room for the descriptor"
    );
    fixture.reset(0x2000);
    fixture.put_words(FILTER_AT + 0x10, &[0x80]);
    let integers = [INFO, 1, INPUT, 1, FILTERS, GAINS];
    let stopped = fixture.try_call(Acm::conv_reverb_shared_input, &integers, &[OUTPUTS]);
    assert!(stopped.is_err(), "block metadata is not known");
}

#[test]
fn channels_route_one_to_one_mono_to_all_or_all_through_one() {
    assert_eq!(routes(1, 2, 2), [(1, 1)]);
    assert_eq!(routes(0, 1, 3), [(0, 0), (1, 1), (2, 2)]);
    assert_eq!(routes(1, 2, 1), [(1, 0)]);
}
