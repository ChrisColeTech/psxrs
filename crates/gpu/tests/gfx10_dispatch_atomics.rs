#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's image atomic in a dispatch, by the whole PS5 path (the AGC submit call,
//! `DISPATCH_DIRECT`, the translator, the dispatch's check and the device), with the stored
//! texels read back and checked.
//!
//! `shaders.rpf@dc8c864` (hash `fc652431`, waves of 32): a thread a texel of an N x N image,
//! N = `a << b` from a pointer at the table's `+0x40`. Where the texel isn't 0, four
//! `image_atomic_umin`s into the T# at `+0x20`: at (x >> b, 0) y / N and at (x >> b, 1)
//! 1 - y / N; at (y >> b, 2) x / N and at (y >> b, 3) 1 - x / N, each as a float's bits (which
//! order as the floats do, when not negative). So each row holds a tile's bounds. The target
//! is `32_UINT`: the device binds it as `R32ui`, the format an image atomic needs.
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
const TARGET: u64 = FREE + 0x3_0000;
/// N = 4 << 3; a tile is 8 texels.
const SHIFTS: [u32; 2] = [4, 3];
const SIDE: u32 = 32;
/// The texels marked: x from 5 to 20, y from 9 to 27.
const MARKED: ([u32; 2], [u32; 2]) = ([5, 20], [9, 27]);

fn marked(x: u32, y: u32) -> bool {
    let ([left, right], [top, bottom]) = MARKED;
    (left..=right).contains(&x) && (top..=bottom).contains(&y)
}

/// The bounds a tile row holds: each tile's least, or `u32::MAX` for one with no mark.
fn expected() -> Vec<u32> {
    let ([left, right], [top, bottom]) = MARKED;
    let side = SIDE as f32;
    let bits = |value: f32| value.to_bits();
    let tiles = |first: u32, last: u32, value: u32| {
        (0..4).map(move |tile| match (first >> 3..=last >> 3).contains(&tile) {
            true => value,
            false => u32::MAX,
        })
    };
    let rows = [
        tiles(left, right, bits(top as f32 / side)).collect::<Vec<_>>(),
        tiles(left, right, bits(1.0 - bottom as f32 / side)).collect(),
        tiles(top, bottom, bits(left as f32 / side)).collect(),
        tiles(top, bottom, bits(1.0 - right as f32 / side)).collect(),
    ];
    rows.concat()
}

fn run(target_format: u32) {
    let (Some((code, hash, registers)), Some(title)) =
        (program("shaders.rpf@dc8c864"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0xfc65_2431);
    title.put(PROGRAM, &words::program(&code, hash));
    let source = TSharp::new(SOURCE, R32_FLOAT, TYPE_2D, [SIDE, SIDE, 1]);
    let target = TSharp::new(TARGET, target_format, TYPE_2D, [4, 4, 1]);
    let texels = (0..SIDE * SIDE).map(|at| f32::from(u8::from(marked(at % SIDE, at / SIDE))));
    source.write(
        &title,
        0,
        &texels.flat_map(f32::to_le_bytes).collect::<Vec<_>>(),
    );
    title.put(TARGET, &vec![0xff; target.bytes()]);
    let constants = [CONSTANTS as u32, (CONSTANTS >> 32) as u32];
    let table = [&source.words()[..], &target.words(), &constants].concat();
    title.put(TABLE, &bytes(&table));
    title.put(CONSTANTS, &bytes(&SHIFTS));
    let user = [TABLE as u32, (TABLE >> 32) as u32];
    // A thread a texel, 64 a group.
    let groups = [SIDE * SIDE / 64, 1, 1];
    let packets = dispatch_waves(hash, &registers, &user, groups, INITIATOR | WAVE32);
    let submitted = title.submit(&[packets]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    title
        .submit(&[copy(target.address, OUT)])
        .expect("the copy");
    let found = target.read(&title, 0);
    let found: Vec<u32> = found
        .as_chunks::<4>()
        .0
        .iter()
        .map(|it| u32::from_le_bytes(*it))
        .collect();
    assert_eq!(found, expected(), "each tile's bounds");
}

#[test]
fn atomic_minimums_into_a_32_bit_unsigned_image_hold_each_tiles_bounds() {
    run(R32_UINT);
}

#[test]
fn atomic_minimums_reach_a_32_bit_float_image_through_an_unsigned_view() {
    run(R32_FLOAT);
}
