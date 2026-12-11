//! The wave model on the device (docs/waves/M7.md §12, §14): the two shapes of side finding
//! #11 (`shader`'s `support/wave_programs.rs`) run as one 64-lane wave in two subgroups of 32
//! over guest memory imported by address, against what the console gives: the last active
//! lane at a shared address, and an uneven loop whose lanes read the other half's LDS in
//! lockstep. And image reads (`support/wave_images.rs`): every lane loads, samples or gathers
//! a known texture through the T# and S# in its SGPRs, which the dispatch binds as a GNM
//! dispatch does. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/wave_images.rs"]
mod wave_images;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use wave_memory::{GUEST, Memory, POISON, TEXTURE, enabled};
use wave_programs::{LOOP_RESOURCES, SAME_ADDRESS, STORE_RESOURCES, UNEVEN_LOOP};

fn run(words: &[u32], resources: u32) -> Option<Memory> {
    if !enabled() {
        return None;
    }
    let memory = Memory::new();
    let binary = wave_programs::program(words, wave_programs::buffer(GUEST, 0x1000));
    gpu::execute_wave(&binary, resources, [1, 1, 1], &memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    Some(memory)
}

#[test]
fn the_last_active_lane_wins_a_divergent_same_address_store() {
    let Some(memory) = run(&SAME_ADDRESS, STORE_RESOURCES) else {
        return;
    };
    let expected = wave_programs::same_address_expected();
    let found = memory.read(expected.len() + 1);
    assert_eq!(&found[..expected.len()], &expected[..]);
    // Lane 20 and up stored nothing past the run.
    assert_eq!(found[expected.len()], POISON);
}

#[test]
fn an_uneven_loop_reads_the_other_half_through_lds_in_lockstep() {
    let Some(memory) = run(&UNEVEN_LOOP, LOOP_RESOURCES) else {
        return;
    };
    let expected = wave_programs::uneven_loop_expected();
    assert_eq!(memory.read(64), expected);
}

/// Runs `read` over the texture; answers each lane's four floats.
fn read_texture(read: &[u32]) -> Option<Vec<[f32; 4]>> {
    read_through(read, wave_images::texture(TEXTURE), wave_images::sampler())
}

/// Runs `read` over the texture through a T# and an S#; answers each lane's four floats.
fn read_through(read: &[u32], texture: [u32; 8], sampler: [u32; 4]) -> Option<Vec<[f32; 4]>> {
    if !enabled() {
        return None;
    }
    let mut memory = Memory::new();
    let pitch = u64::from(wave_images::PITCH) * 4;
    for y in 0..wave_images::SIDE {
        for x in 0..wave_images::SIDE {
            let at = TEXTURE + u64::from(y) * pitch + u64::from(x) * 4;
            memory.put(at, u32::from_le_bytes(wave_images::texel(x, y)));
        }
    }
    let mut user = wave_programs::buffer(GUEST, 0x1000);
    user.extend(texture);
    user.extend(sampler);
    let binary = wave_programs::program(&wave_images::image_program(read), user);
    gpu::execute_wave(&binary, wave_images::IMAGE_RESOURCES, [1, 1, 1], &memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    let words = memory.read(64 * 4);
    let lanes = words
        .chunks(4)
        .map(|it| [0, 1, 2, 3].map(|c| f32::from_bits(it[c])));
    Some(lanes.collect())
}

fn check(read: &[u32]) {
    let Some(found) = read_texture(read) else {
        return;
    };
    let expected = wave_images::expected(read);
    for (lane, (found, expected)) in found.iter().zip(&expected).enumerate() {
        let close = (found.iter().zip(expected)).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(close, "lane {lane}: {found:?}, expected {expected:?}");
    }
}

/// A sample or a gather through an S# with `FORCE_DEGAMMA` (word 0, bit 20) reads its colour
/// decoded from sRGB and its alpha as it is; an sRGB T# (number type 9) is decoded once, by
/// its view; a fetch has no sampler. The module reads both words at run time.
#[test]
fn a_forcing_sampler_decodes_what_the_wave_samples() {
    let decoded = |encoded: f32| match encoded <= 0.04045 {
        true => encoded / 12.92,
        false => ((encoded + 0.055) / 1.055).powf(2.4),
    };
    let (plain, mut srgb) = (wave_images::texture(TEXTURE), wave_images::texture(TEXTURE));
    srgb[1] |= 9 << 26;
    let mut forcing = wave_images::sampler();
    forcing[0] |= 1 << 20;
    let sample = &wave_images::SAMPLE_LZ[..];
    for (read, texture, sampler, decodes) in [
        (sample, plain, forcing, true),
        (sample, plain, wave_images::sampler(), false),
        (sample, srgb, forcing, true),
        (&wave_images::GATHER4_LZ[..], plain, forcing, true),
        (&wave_images::LOAD[..], plain, forcing, false),
    ] {
        let Some(found) = read_through(read, texture, sampler) else {
            return;
        };
        // A gather's four values are all red.
        let colours = if read == wave_images::GATHER4_LZ {
            4
        } else {
            3
        };
        for (lane, (found, raw)) in found.iter().zip(wave_images::expected(read)).enumerate() {
            for channel in 0..4 {
                let wanted = match decodes && channel < colours {
                    true => decoded(raw[channel]),
                    false => raw[channel],
                };
                let close = (found[channel] - wanted).abs() < 2e-3;
                assert!(close, "{read:x?} lane {lane}: {found:?}, raw {raw:?}");
            }
        }
    }
}

#[test]
fn every_lane_loads_its_texel() {
    check(&wave_images::LOAD);
}

#[test]
fn every_lane_loads_its_texel_at_a_level() {
    check(&wave_images::LOAD_MIP);
}

#[test]
fn every_lane_samples_its_texel_at_level_zero() {
    check(&wave_images::SAMPLE_LZ);
}

#[test]
fn every_lane_gathers_the_red_of_four_texels() {
    check(&wave_images::GATHER4_LZ);
}

/// An image of integer texels (the T# says UINT) is fetched as its words: each lane's four
/// registers hold the RGBA8 texel's four bytes, not floats (M7.md §14.3).
#[test]
fn an_integer_texel_is_fetched_as_its_words() {
    if !enabled() {
        return;
    }
    let mut memory = Memory::new();
    let pitch = u64::from(wave_images::PITCH) * 4;
    for y in 0..wave_images::SIDE {
        for x in 0..wave_images::SIDE {
            let at = TEXTURE + u64::from(y) * pitch + u64::from(x) * 4;
            memory.put(at, u32::from_le_bytes(wave_images::texel(x, y)));
        }
    }
    let mut user = wave_programs::buffer(GUEST, 0x1000);
    let mut descriptor = wave_images::texture(TEXTURE);
    // Number format 4 (UINT), data format 10 (R8G8B8A8): an R8G8B8A8_UINT view.
    descriptor[1] = descriptor[1] & !(0xf << 26) | 4 << 26;
    user.extend(descriptor);
    let mut binary = wave_programs::program(&wave_images::image_program(&wave_images::LOAD), user);
    binary.registers.texel_numbers = vec![(4, shader::TexelNumber::Unsigned)];
    gpu::execute_wave(&binary, wave_images::IMAGE_RESOURCES, [1, 1, 1], &memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    let words = memory.read(64 * 4);
    for (lane, found) in (0..).zip(words.chunks(4)) {
        let (x, y) = (lane & 7, lane >> 3);
        let texel = wave_images::texel(x, y);
        let expected = [0, 1, 2, 3].map(|c| u32::from(texel[c]));
        assert_eq!(found, expected, "lane {lane}");
    }
}

/// 10_11_11 float (6) and 2_10_10_10 unorm (9) loads read each component's bits.
#[test]
fn packed_typed_loads_read_each_component() {
    for (data, number) in [(6, 7), (9, 0)] {
        if !enabled() {
            return;
        }
        let mut memory = Memory::new();
        let input = GUEST + 0x2000;
        for lane in 0..64 {
            memory.put(
                input + u64::from(lane) * 4,
                wave_programs::packed_case(data, lane).0,
            );
        }
        let mut user = wave_programs::buffer(GUEST, 0x1000);
        user.extend(wave_programs::typed_buffer(input, 0x100, (data, number)));
        let binary = wave_programs::program(&wave_programs::PACKED_LOAD, user);
        gpu::execute_wave(&binary, wave_programs::PACKED_RESOURCES, [1, 1, 1], &memory)
            .unwrap_or_else(|error| panic!("{error:?}"));
        let words = memory.read(64 * 4);
        for (lane, found) in (0..).zip(words.chunks(4)) {
            let expected = wave_programs::packed_case(data, lane).1;
            let found = [0, 1, 2, 3].map(|c| f32::from_bits(found[c]));
            let close = (found.iter().zip(&expected)).all(|(a, b)| (a - b).abs() < 1e-6);
            assert!(
                close,
                "format {data} lane {lane}: {found:?}, not {expected:?}"
            );
        }
    }
}
