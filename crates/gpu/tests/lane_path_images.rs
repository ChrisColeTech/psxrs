//! The lane path's images on the device (docs/waves/W1c.md §1.3): the image reads and store of
//! `wave_images` through a T# and S# in user data, bound as the draws bind them, against what
//! GCN gives. Opt-in: `PSXRS_VULKAN=1`; run one at a time.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "../../shader/tests/support/wave_images.rs"]
mod wave_images;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use gpu::LaneBound;
use wave_memory::{GUEST, Memory, TEXTURE, enabled};

fn lane(binary: &shader::ShaderBinary, memory: &Memory) -> LaneBound {
    gpu::execute_lane(binary, [1, 1, 1], memory).unwrap_or_else(|error| panic!("{error:?}"))
}

/// The texture of `wave_images` at `TEXTURE`, its T# (with `number` as its number format,
/// when given) and S# after the output V#.
fn textured(read: &[u32], number: Option<u32>) -> (Memory, shader::ShaderBinary) {
    let mut memory = Memory::new();
    let pitch = u64::from(wave_images::PITCH) * 4;
    for y in 0..wave_images::SIDE {
        for x in 0..wave_images::SIDE {
            let at = TEXTURE + u64::from(y) * pitch + u64::from(x) * 4;
            memory.put(at, u32::from_le_bytes(wave_images::texel(x, y)));
        }
    }
    let mut descriptor = wave_images::texture(TEXTURE);
    if let Some(number) = number {
        descriptor[1] = descriptor[1] & !(0xf << 26) | number << 26;
    }
    let mut user = wave_programs::buffer(GUEST, 0x1000);
    user.extend(descriptor);
    user.extend(wave_images::sampler());
    let resources = wave_images::IMAGE_RESOURCES;
    let binary = lane_programs::binary(read, user, resources, [64, 1, 1]);
    (memory, binary)
}

fn read_texture(read: &[u32]) {
    if !enabled() {
        return;
    }
    let (memory, binary) = textured(&wave_images::image_program(read), None);
    assert_eq!(lane(&binary, &memory).images, 1);
    let words = memory.read(64 * 4);
    let expected = wave_images::expected(read);
    for (lane, (found, expected)) in words.chunks(4).zip(&expected).enumerate() {
        let found = [0, 1, 2, 3].map(|c| f32::from_bits(found[c]));
        // The device's filtering of unorm texels: within the 1e-6 the wave model's tests take.
        let close = (found.iter().zip(expected)).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(close, "lane {lane}: {found:?}, expected {expected:?}");
    }
}

#[test]
fn every_lane_loads_its_texel() {
    read_texture(&wave_images::LOAD);
}

#[test]
fn every_lane_loads_its_texel_at_a_level() {
    read_texture(&wave_images::LOAD_MIP);
}

#[test]
fn every_lane_samples_its_texel_at_level_zero() {
    read_texture(&wave_images::SAMPLE_LZ);
}

#[test]
fn every_lane_gathers_the_red_of_four_texels() {
    read_texture(&wave_images::GATHER4_LZ);
}

/// A UINT T# is fetched as its words (the second compile's texel numbers), as the wave
/// model fetches it.
#[test]
fn an_integer_texel_is_fetched_as_its_words() {
    if !enabled() {
        return;
    }
    let program = wave_images::image_program(&wave_images::LOAD);
    let (memory, binary) = textured(&program, Some(4));
    lane(&binary, &memory);
    for (lane, found) in (0..).zip(memory.read(64 * 4).chunks(4)) {
        let texel = wave_images::texel(lane & 7, lane >> 3);
        let expected = [0, 1, 2, 3].map(|c| u32::from(texel[c]));
        assert_eq!(found, expected, "lane {lane}");
    }
}

/// A sample through an S# with `FORCE_DEGAMMA` (word 0, bit 20; the S# is user SGPR 12)
/// reads red, green and blue decoded from sRGB and alpha as it is, as a draw's does
/// (`device_degamma.rs`); an sRGB T# (number type 9) is decoded once, by its view.
#[test]
fn a_forcing_sampler_decodes_what_a_lane_samples() {
    if !enabled() {
        return;
    }
    let decoded = |encoded: f32| match encoded <= 0.04045 {
        true => encoded / 12.92,
        false => ((encoded + 0.055) / 1.055).powf(2.4),
    };
    let program = wave_images::image_program(&wave_images::SAMPLE_LZ);
    let plain = wave_images::expected(&wave_images::SAMPLE_LZ);
    for (number, forced, decodes) in [
        (None, true, true),
        (None, false, false),
        (Some(9), true, true),
    ] {
        let (memory, mut binary) = textured(&program, number);
        binary.registers.user_sgprs[12] |= u32::from(forced) << 20;
        lane(&binary, &memory);
        for (lane, (found, plain)) in memory.read(64 * 4).chunks(4).zip(&plain).enumerate() {
            let found = [0, 1, 2, 3].map(|c| f32::from_bits(found[c]));
            let colour = |value: f32| if decodes { decoded(value) } else { value };
            let wanted = [
                colour(plain[0]),
                colour(plain[1]),
                colour(plain[2]),
                plain[3],
            ];
            // The device's power and its sRGB view, to an 8-bit texel's step.
            let close = (found.iter().zip(wanted)).all(|(a, b)| (a - b).abs() < 2e-3);
            assert!(
                close,
                "{number:?} {forced} lane {lane}: {found:?}, not {wanted:?}"
            );
        }
    }
}

#[test]
fn every_lane_stores_its_texel_to_guest_memory() {
    if !enabled() {
        return;
    }
    let (memory, binary) = textured(&wave_images::STORE_TEXEL, None);
    assert_eq!(lane(&binary, &memory).images, 1);
    let side = wave_images::SIDE;
    for lane in 0..64 {
        let (x, y) = (lane % side, lane / side);
        let at = TEXTURE + u64::from(y * wave_images::PITCH + x) * 4;
        let found = memory.read_at(at, 1)[0].to_le_bytes();
        let expected = wave_images::stored_texel(lane);
        assert_eq!(found, expected, "lane {lane} at ({x}, {y})");
    }
}
