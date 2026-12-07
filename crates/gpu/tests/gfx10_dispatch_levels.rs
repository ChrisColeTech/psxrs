#![allow(clippy::expect_used, clippy::panic)]

//! A dispatch that stores and loads at a mip level other than 0, by the whole PS5 path (the AGC
//! submit call, `DISPATCH_DIRECT`, the translator, the dispatch's check and the device), with
//! the stored texels read back and checked.
//!
//! `eboot.bin@ab1dfa7` (hash `86973c2e`, the mip-chain downsample GTA VI's run stopped at,
//! 413.8 s, run p5): a thread a texel, `image_load_mip` from the T# at the table's `+0x20` at
//! (x + s4, y + s5) of level s7, `image_store_mip` of the four channels into the T# at `+0` at
//! (x + s2, y + s3) of level s6. Here both T#s are 8_8_8_8_UINT chains of four levels (64 x 128
//! down to 8 x 16): level 2 of the source goes to level 3 of the target, by one group of 8 x 16
//! threads. The device binds the target as a view of level 3 alone (`image_levels`), so level 3
//! holds the source's texels and levels 0 to 2 still hold what they held.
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
const OUT: u64 = FREE + 0x2000;
const SOURCE: u64 = FREE + 0x1_0000;
const TARGET: u64 = FREE + 0x8_0000;
const SIZE: [u32; 3] = [64, 128, 1];
const LEVELS: u32 = 4;
const RGBA8_UINT: u32 = 60;
const GROUP: u32 = 8;
/// The level stored to (s6) and the level loaded from (s7).
const STORED: usize = 3;
const LOADED: usize = 2;
const KEPT: u8 = 0x5a;

/// The texels of a level, a pattern of the level and the byte's place.
fn pattern(level: usize, count: usize) -> Vec<u8> {
    (0..count)
        .map(|at| (at * 7 + at / 251 + level * 53) as u8)
        .collect()
}

#[test]
fn a_store_at_level_3_reaches_that_level_alone() {
    let (Some((code, hash, registers)), Some(title)) = (program("eboot.bin@ab1dfa7"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0x8697_3c2e);
    title.put(PROGRAM, &words::program(&code, hash));
    let chain = |address| TSharp::new(address, RGBA8_UINT, TYPE_2D, SIZE).levels(LEVELS);
    let (source, target) = (chain(SOURCE), chain(TARGET));
    // The source's levels each hold their own pattern; the target's all hold one byte, which
    // the store must leave alone in every level but 3.
    let width = |level: usize| (SIZE[0] as usize >> level).max(1);
    let height = |level: usize| (SIZE[1] as usize >> level).max(1);
    let level_bytes = |level: usize| width(level) * height(level) * 4;
    title.put(SOURCE, &vec![0; source.bytes()]);
    title.put(TARGET, &vec![0; target.bytes()]);
    for level in 0..LEVELS as usize {
        source.write(&title, level, &pattern(level, level_bytes(level)));
        target.write(&title, level, &vec![KEPT; level_bytes(level)]);
    }
    let table = bytes(&[&target.words()[..], &source.words()].concat());
    title.put(TABLE, &table);
    let (stored, loaded) = (STORED as u32, LOADED as u32);
    let user = [
        TABLE as u32,
        (TABLE >> 32) as u32,
        0,
        0,
        0,
        0,
        stored,
        loaded,
    ];
    let groups = [
        width(STORED) as u32 / GROUP,
        height(STORED) as u32 / GROUP,
        1,
    ];
    let packets = dispatch(hash, &registers, &user, groups);
    let submitted = title.submit(&[packets]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    title
        .submit(&[copy(target.address, OUT)])
        .expect("the copy");
    let wanted = pattern(LOADED, level_bytes(LOADED));
    // The load's level is 16 x 32; the 8 x 16 threads reach its texels (x, y) of x < 8, y < 16.
    let stride = width(LOADED) * 4;
    let mut expected = Vec::new();
    for row in 0..height(STORED) {
        expected.extend_from_slice(&wanted[row * stride..row * stride + width(STORED) * 4]);
    }
    let found = target.read(&title, STORED);
    let wrong = found.iter().zip(&expected).filter(|(a, b)| a != b).count();
    println!("level {STORED}: {} bytes, {wrong} wrong", expected.len());
    assert_eq!(
        wrong, 0,
        "bytes of level {STORED} that differ from the source's"
    );
    for level in (0..LEVELS as usize).filter(|level| *level != STORED) {
        let other = target.read(&title, level);
        let changed = other.iter().filter(|byte| **byte != KEPT).count();
        println!("level {level}: {} bytes, {changed} changed", other.len());
        assert_eq!(changed, 0, "bytes of level {level} the store changed");
    }
}
