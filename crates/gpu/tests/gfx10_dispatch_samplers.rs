#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's samples in dispatches, by the whole PS5 path (the AGC submit call,
//! `DISPATCH_DIRECT`, the translator, the dispatch's check and the device), with the stored
//! texels read back and checked.
//!
//! `shaders.rpf@eaf7031` (hash `ba51b070`), a level filter: each thread samples
//! `image_sample_l` at its texel's centre times a scale, at a level, from the T# at the
//! table's start through an S# the program builds (bilinear), and stores the four channels
//! at its place in the T# at `+0x20`. The scale and level are at a pointer at `+0x40`.
//! Opt-in: `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<GTA VI's folder>`.

#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/gfx10_images.rs"]
mod images;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use images::*;
use title::{FREE, Title};

const TABLE: u64 = FREE;
const CONSTANTS: u64 = FREE + 0x1000;
const OUT: u64 = FREE + 0x2000;
const SOURCE: u64 = FREE + 0x1_0000;
const TARGET: u64 = FREE + 0x4_0000;
const POISON: u8 = 0xcc;

/// Source texel (x, y): x, y, x times y over 64, and 1.
fn source_texel(x: u32, y: u32) -> [f32; 4] {
    let (x, y) = (x as f32, y as f32);
    [x, y, x * y / 64.0, 1.0]
}

fn texels(size: u32, texel: impl Fn(u32, u32) -> [f32; 4]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for y in 0..size {
        for x in 0..size {
            bytes.extend(texel(x, y).iter().flat_map(|it| it.to_le_bytes()));
        }
    }
    bytes
}

/// Runs the filter from `source` (shown from `level` on) into the 32 x 32 `target`.
fn filter(title: &Title, code: &Program, source: TSharp, level: f32, target: TSharp) {
    let (code, hash, registers) = code;
    title.put(PROGRAM, &words::program(code, *hash));
    let constants = [CONSTANTS as u32, (CONSTANTS >> 32) as u32];
    let table = [&source.words()[..], &target.words(), &constants].concat();
    title.put(TABLE, &bytes(&table));
    let scale = (1.0f32 / 32.0).to_bits();
    title.put(CONSTANTS, &bytes(&[scale, scale, level.to_bits(), 0]));
    let user = [TABLE as u32, (TABLE >> 32) as u32];
    let submitted = title.submit(&[dispatch(*hash, registers, &user, [4, 4, 1])]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
}

/// A level of the target's texels, after a copy reads its memory.
fn stored(title: &Title, target: TSharp, level: usize) -> Vec<[f32; 4]> {
    title
        .submit(&[copy(target.address, OUT)])
        .expect("the copy");
    let read = floats(&target.read(title, level));
    read.as_chunks::<4>().0.to_vec()
}

/// Each 32 x 32 texel's centre is between four of a 64 x 64 level's, which bilinear weighs
/// alike.
fn halved(x: u32, y: u32) -> [f32; 4] {
    let (x, y) = (2.0 * x as f32 + 0.5, 2.0 * y as f32 + 0.5);
    [x, y, x * y / 64.0, 1.0]
}

fn wrong(found: &[[f32; 4]], expected: impl Fn(u32, u32) -> [f32; 4]) -> usize {
    let near = |(found, expected): (&f32, f32)| (found - expected).abs() <= 1e-3;
    let mut wrong = 0;
    for (index, texel) in found.iter().enumerate() {
        let (x, y) = (index as u32 % 32, index as u32 / 32);
        if !texel.iter().zip(expected(x, y)).all(near) {
            if wrong < 4 {
                println!("({x}, {y}): {texel:?}, expected {:?}", expected(x, y));
            }
            wrong += 1;
        }
    }
    wrong
}

#[test]
fn a_bilinear_sample_through_a_built_sampler_halves_an_image() {
    let (Some(code), Some(title)) = (program("shaders.rpf@eaf7031"), Title::new()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(code.1, 0xba51_b070);
    let source = TSharp::new(SOURCE, RGBA32_FLOAT, TYPE_2D, [64, 64, 1]);
    let target = TSharp::new(TARGET, RGBA32_FLOAT, TYPE_2D, [32, 32, 1]);
    title.put(TARGET, &vec![POISON; target.bytes()]);
    source.write(&title, 0, &texels(64, source_texel));
    filter(&title, &code, source, 0.0, target);
    assert_eq!(wrong(&stored(&title, target, 0), halved), 0, "texels");
}

#[test]
fn a_sample_at_level_one_reads_that_level() {
    let (Some(code), Some(title)) = (program("shaders.rpf@eaf7031"), Title::new()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    let source = TSharp::new(SOURCE, RGBA32_FLOAT, TYPE_2D, [64, 64, 1]).levels(2);
    let target = TSharp::new(TARGET, RGBA32_FLOAT, TYPE_2D, [32, 32, 1]);
    title.put(TARGET, &vec![POISON; target.bytes()]);
    source.write(&title, 0, &texels(64, |_, _| [1000.0; 4]));
    source.write(&title, 1, &texels(32, source_texel));
    // At level 1 each target texel's centre is one of level 1's.
    filter(&title, &code, source, 1.0, target);
    assert_eq!(wrong(&stored(&title, target, 0), source_texel), 0, "texels");
}

/// GTA VI's own use of the filter: the next level of one surface from the one before. The
/// device keeps the surface whole; one binding samples level 0, the other stores level 1.
#[test]
fn a_dispatch_filters_a_surfaces_level_into_its_next() {
    let (Some(code), Some(title)) = (program("shaders.rpf@eaf7031"), Title::new()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    let surface = TSharp::new(SOURCE, RGBA32_FLOAT, TYPE_2D, [64, 64, 1]).levels(2);
    let (source, target) = (surface.shown(0), surface.shown(1));
    title.put(SOURCE, &vec![POISON; surface.bytes()]);
    surface.write(&title, 0, &texels(64, source_texel));
    filter(&title, &code, source, 0.0, target);
    assert_eq!(wrong(&stored(&title, target, 1), halved), 0, "level 1");
    let level = floats(&surface.read(&title, 0));
    let expected = floats(&texels(64, source_texel));
    assert_eq!(level, expected, "level 0 as it was");
}
