//! `libSceNgs2`: the lifecycle the titles call, and a render whose output is checked sample
//! by sample against what the patched graph must produce (docs/waves/X8.md).
#![allow(clippy::expect_used)]

mod ngs2_fixture;
#[allow(dead_code)]
mod support;

use ngs2_fixture::{Fixture, INFO, LIST, MASTERING, OUT, SAMPLERS, SYSTEM, WAVE, words};
use os::Value;

const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;
const OK: Value = Value::Integer(0);

#[test]
fn systems_racks_and_voice_handles() {
    let fixture = Fixture::new();
    assert_eq!(fixture.call("pgFAiLR5qT4", vec![0, 0]), 0x804a_8010);
    assert_eq!(fixture.call("pgFAiLR5qT4", vec![0, INFO]), 0);
    assert_eq!(fixture.word(INFO + 8), 0x400, "a system's working buffer");
    assert_eq!(fixture.call("0eFLVCfWVds", vec![0x1000, 0, INFO]), 0);
    assert_eq!(fixture.word(INFO + 8), 0x400 + 256 * 0x100, "256 voices");
    let early = fixture.call("cLV4aiT9JpA", vec![SYSTEM, 0x1000, 0, INFO, OUT]);
    assert_eq!(early, 0x804a_8201, "no such system yet");
    fixture.graph();
    assert_eq!(fixture.call("MwmHz8pAdAo", vec![SAMPLERS, 3, OUT]), 0);
    assert_eq!(fixture.word(OUT), SAMPLERS + 0x400 + 3 * 0x100);
    let voice_of = |rack: u64, index: u64| fixture.call("MwmHz8pAdAo", vec![rack, index, OUT]);
    assert_eq!(voice_of(SAMPLERS, 256), 0x804a_8305);
    assert_eq!(voice_of(MASTERING, 1), 0x804a_8305);
    assert_eq!(voice_of(0x1234, 0), 0x804a_8202);
    assert_eq!(
        fixture.call("uu94irFOGpA", vec![SAMPLERS, LIST]),
        0x804a_8203
    );
    assert_eq!(
        fixture.call("uu94irFOGpA", vec![SAMPLERS + 0x400, 0]),
        0x804a_8360
    );
    // a reverb rack and a VAG sampler are valid on the console and not carried: by name
    let reverb = fixture.try_call("0eFLVCfWVds", vec![0x2001, 0, INFO]);
    assert!(reverb.expect_err("reverb").to_string().contains("0x2001"));
    let setup = (0x1000_0000, words(&[0x1c, 1, 48_000, 0, 0, 0, 0, 0]));
    let vag = fixture.control(SAMPLERS + 0x400, &[setup]);
    assert!(vag.expect_err("vag").to_string().contains("0x1c"));
    assert_eq!(fixture.call("lCqD7oycmIM", vec![SAMPLERS, INFO]), 0);
    assert_eq!(
        fixture.word(INFO),
        SAMPLERS,
        "the working buffer is handed back"
    );
    assert_eq!(fixture.call("lCqD7oycmIM", vec![SAMPLERS, 0]), 0x804a_8202);
    assert_eq!(fixture.call("u-WrYDaJA3k", vec![SYSTEM, 0]), 0);
    assert_eq!(
        voice_of(MASTERING, 0),
        0x804a_8202,
        "its racks went with it"
    );
    assert_eq!(fixture.call("u-WrYDaJA3k", vec![SYSTEM, 0]), 0x804a_8201);
}

#[test]
fn a_mono_sampler_reaches_a_stereo_master_at_minus_three_decibels() {
    let fixture = Fixture::new();
    fixture.graph();
    let (voice, master) = (SAMPLERS + 0x400, MASTERING + 0x400);
    // 300 frames of a ramp at the system's rate: one grain and 44 frames more
    let ramp: Vec<u8> = (0..300i16).flat_map(|n| (n * 100).to_le_bytes()).collect();
    fixture.poke(WAVE, &ramp);
    let play = (6u32, words(&[1, 0]));
    let unset = fixture.control(voice, std::slice::from_ref(&play));
    assert_eq!(unset.expect("play"), Value::Integer(0x804a_8351));
    let mut patch = words(&[0, 0]);
    patch.extend_from_slice(&MASTERING.to_le_bytes());
    let list = [
        (0x1000_0000, words(&[0x12, 1, 48_000, 0, 0, 0, 0, 0])),
        (0x1000_0001, fixture.blocks(600, 0, 300)),
        (5, patch),
        play.clone(),
    ];
    assert_eq!(fixture.control(voice, &list).expect("sampler"), OK);
    let setup = (0x3000_0000, words(&[2, 0]));
    assert_eq!(fixture.control(master, &[setup, play]).expect("master"), OK);

    let grain = fixture.render(0x18, 2);
    let (frames, _) = grain.as_chunks::<4>();
    for (index, pair) in frames.as_chunks::<2>().0.iter().enumerate() {
        let expected = (index as f32 * 100.0 / 32_768.0) * HALF_POWER;
        for side in pair {
            let found = f32::from_le_bytes(*side);
            assert!((found - expected).abs() < 1e-6, "frame {index}");
        }
    }
    // the second grain: the last 44 frames as 16-bit, then silence
    let grain = fixture.render(0x12, 2);
    let (frames, _) = grain.as_chunks::<2>();
    let sample = |index: usize| i16::from_le_bytes(frames[index * 2]);
    let expected = |frame: f32| (frame * 100.0 * HALF_POWER).round_ties_even() as i16;
    assert_eq!((sample(0), sample(43)), (expected(256.0), expected(299.0)));
    assert_eq!((sample(44), sample(255)), (0, 0));
    let third = fixture.render(0x12, 2);
    assert!(third.iter().all(|byte| *byte == 0), "the voice is over");
}

#[test]
fn a_looping_float_block_is_resampled_and_scaled_by_its_port() {
    let fixture = Fixture::new();
    fixture.graph();
    let (voice, master) = (SAMPLERS + 0x400, MASTERING + 0x400);
    // four stereo float frames at half the system's rate, looping for ever
    let wave: Vec<u8> = [0.0f32, 1.0, 0.2, 0.8, 0.4, 0.6, 0.6, 0.4]
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    fixture.poke(WAVE, &wave);
    let mut patch = words(&[0, 0]);
    patch.extend_from_slice(&master.to_le_bytes());
    let list = [
        (0x1000_0000, words(&[0x18, 2, 24_000, 0, 0, 0, 0, 0])),
        (0x1000_0001, fixture.blocks(32, u32::MAX, 4)),
        (5, patch),
        (2, words(&[0, 0.5f32.to_bits()])),
        (6, words(&[1, 0])),
    ];
    assert_eq!(fixture.control(voice, &list).expect("sampler"), OK);
    let master_list = [(0x3000_0000, words(&[2, 0])), (6, words(&[1, 0]))];
    assert_eq!(fixture.control(master, &master_list).expect("master"), OK);
    let grain = fixture.render(0x18, 2);
    let (frames, _) = grain.as_chunks::<4>();
    let pairs = frames.as_chunks::<2>().0;
    let left: Vec<f32> = pairs
        .iter()
        .map(|pair| f32::from_le_bytes(pair[0]))
        .collect();
    let right = f32::from_le_bytes(frames[1]);
    // half volume; every other output frame lies between two source frames; the frame
    // past the block's last holds it, then the loop starts again
    let expected = [0.0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.3, 0.0, 0.05];
    for (index, value) in expected.iter().enumerate() {
        assert!(
            (left[index] - value).abs() < 1e-6,
            "frame {index}: {}",
            left[index]
        );
    }
    assert!((right - 0.5).abs() < 1e-6);
    // exit loop: the block plays to its end and the voice empties
    let exit = fixture.control(voice, &[(0x1000_0004, vec![])]);
    assert_eq!(exit.expect("exit"), OK);
    fixture.render(0x18, 2);
    assert!(fixture.render(0x18, 2).iter().all(|byte| *byte == 0));
}

#[test]
fn a_wave_image_parses_into_one_block() {
    let fixture = Fixture::new();
    let mut image = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
    image.extend_from_slice(&[1, 0, 2, 0]);
    image.extend_from_slice(&words(&[44_100, 176_400]));
    image.extend_from_slice(&[4, 0, 16, 0]);
    image.extend_from_slice(b"data");
    image.extend_from_slice(&words(&[400]));
    image.resize(44 + 400, 0);
    fixture.poke(WAVE, &image);
    assert_eq!(fixture.call("hyVLT2VlOYk", vec![0, 444, OUT]), 0x804a_8055);
    assert_eq!(fixture.call("hyVLT2VlOYk", vec![WAVE, 444, OUT]), 0);
    let info = fixture.peek(OUT, 0x48 + 40);
    let field = |at: usize| u32::from_le_bytes(info[at..at + 4].try_into().expect("u32"));
    assert_eq!([field(0), field(4), field(8)], [0x12, 2, 44_100]);
    assert_eq!([field(0x18), field(0x1c), field(0x28)], [44, 400, 100]);
    assert_eq!(
        [field(0x44), field(0x48), field(0x50), field(0x60)],
        [1, 44, 400, 100]
    );
    fixture.poke(WAVE, b"OggS........");
    assert_eq!(
        fixture.call("hyVLT2VlOYk", vec![WAVE, 444, OUT]),
        0x804a_8432
    );
}

/// Burst Re:Newal's first two calls on its mastering voice: a two-channel setup, then an
/// event block naming no event. The list succeeds and the voice stays as it was (not
/// playing: a grain is silence); an event id that is no event at all still stops by name.
#[test]
fn an_event_block_without_an_event_leaves_the_voice_as_it_is() {
    let fixture = Fixture::new();
    fixture.graph();
    let voice = MASTERING + 0x400;
    let setup = (0x3000_0000, words(&[2, 0]));
    assert_eq!(fixture.control(voice, &[setup]), Ok(OK));
    assert_eq!(fixture.control(voice, &[(6, words(&[0]))]), Ok(OK));
    assert!(fixture.render(0x12, 2).iter().all(|byte| *byte == 0));
    assert_eq!(fixture.control(voice, &[(6, words(&[1]))]), Ok(OK), "play");
    assert_eq!(fixture.control(voice, &[(6, words(&[0]))]), Ok(OK));
    let error = fixture
        .control(voice, &[(6, words(&[3]))])
        .expect_err("no such event");
    assert!(format!("{error:?}").contains("event 0x3 on a Mastering voice"));
}
