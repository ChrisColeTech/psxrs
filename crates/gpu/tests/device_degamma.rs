#![allow(dead_code, clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a draw that samples through an S# with `FORCE_DEGAMMA` (word 0,
//! bit 20) reads the texture's colour decoded from sRGB, and its alpha as it is; a T# whose
//! number type already decodes is decoded once. First Light's last pass reads its finished
//! frame this way before it encodes it: undecoded, the whole picture was encoded twice.

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::Host;
use gpu::model::descriptors::Texture;
use scene::{Memory, SCREEN, SIZE, TEXTURES, draw_with, pixel, screen, tile};

const SIDE: u32 = 64;
const FORCE_DEGAMMA: u32 = 1 << 20;
/// Clamped, point filters, every level allowed (`scene::draw`'s sampler).
const SAMPLER: [u32; 4] = [0x92, 0xfff << 12, 1 << 26, 0];

/// A 64 x 64 `8_8_8_8` 2D T# of number type `number`, red, green, blue, alpha in order.
fn sharp(number: u32) -> [u32; 8] {
    let third = 0xfac | 13 << 20 | 9 << 28;
    [
        (TEXTURES >> 8) as u32,
        10 << 20 | number << 26,
        (SIDE - 1) | (SIDE - 1) << 14,
        third,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ]
}

fn parts(x: u32, y: u32) -> [u8; 3] {
    [x * 4, y * 4, 33].map(|value| value as u8)
}

fn decoded(byte: u8) -> u8 {
    let encoded = f32::from(byte) / 255.0;
    let linear = match encoded <= 0.04045 {
        true => encoded / 12.92,
        false => ((encoded + 0.055) / 1.055).powf(2.4),
    };
    (linear * 255.0).round() as u8
}

/// What the screen shows of the texture drawn through `sampler` as number type `number`.
fn shown(host: &Host, number: u32, sampler: [u32; 4]) -> Vec<[u8; 3]> {
    let memory = Memory::new(0x10_0000);
    let words = sharp(number);
    let surface = Texture::from_words(words).surface().expect("surface");
    tile(&memory, TEXTURES, &surface, &|_, x, y, _| {
        [&parts(x, y)[..], &[255]].concat()
    });
    draw_with(
        host,
        &memory,
        SCREEN,
        (words, sampler),
        &pixel([0.0; 2], false),
    );
    screen(host, &memory)
}

fn check(found: &[[u8; 3]], decodes: bool, what: &str) {
    assert_eq!(found.len(), (SIZE * SIZE) as usize, "{what}: a whole frame");
    for (index, pixel) in (0..).zip(found) {
        let texel = |place: u32| (place * 2 + 1) * SIDE / (SIZE * 2);
        let (x, y) = (texel(index % SIZE), texel(index / SIZE));
        let wanted = parts(x, y).map(|byte| if decodes { decoded(byte) } else { byte });
        let close = pixel.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(close, "{what}: ({x}, {y}) is {pixel:?}, not {wanted:?}");
    }
}

#[test]
fn a_sampler_that_forces_degamma_decodes_what_it_reads() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    let forced = [SAMPLER[0] | FORCE_DEGAMMA, SAMPLER[1], SAMPLER[2], 0];
    check(&shown(&host, 0, SAMPLER), false, "a plain sampler");
    check(&shown(&host, 0, forced), true, "a forcing sampler");
    // An sRGB T# decodes by itself: once, with either sampler.
    check(&shown(&host, 9, SAMPLER), true, "an sRGB T#");
    check(&shown(&host, 9, forced), true, "an sRGB T#, forced");
    // And the plain sampler after the forcing one is the plain module again.
    check(&shown(&host, 0, SAMPLER), false, "a plain sampler again");
}
