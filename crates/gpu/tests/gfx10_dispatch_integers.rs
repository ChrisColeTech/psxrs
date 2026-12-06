#![allow(clippy::expect_used, clippy::panic)]

//! Images of integer texels in a dispatch, by the whole PS5 path (the AGC submit call,
//! `DISPATCH_DIRECT`, the translator, the dispatch's check and the device), with the stored
//! texels read back and checked.
//!
//! `eboot.bin@ab1dfa7` (hash `86973c2e`, waves of 64, 8 x 8 threads a group): the program GTA
//! VI's run stopped at. A thread a texel: `image_load_mip` from the T# at the table's `+0x20`
//! at (x + s4, y + s5) of level s7, `image_store_mip` of the four channels into the T# at `+0`
//! at (x + s2, y + s3) of level s6. GTA VI's target is `8_8_8_8_UINT` (format 60), 64 x 128,
//! linear. The module fetches and stores the texels' integers (`shader::TexelNumber`), so each
//! texel arrives unchanged, whatever its bits would be as a float.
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
const GROUP: u32 = 8;
const RGBA8_UINT: u32 = 60;
const RGBA8_SINT: u32 = 61;
const RGBA16_UINT: u32 = 69;
/// The swizzle mode of a linear surface.
const LINEAR: u32 = 0;

fn run(format: u32, texel_bytes: usize) {
    let (Some((code, hash, registers)), Some(title)) = (program("eboot.bin@ab1dfa7"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0x8697_3c2e);
    title.put(PROGRAM, &words::program(&code, hash));
    let linear = |address| TSharp {
        swizzle: LINEAR,
        ..TSharp::new(address, format, TYPE_2D, SIZE)
    };
    let (source, target) = (linear(SOURCE), linear(TARGET));
    // Every byte value, and channels whose high bits are set (a NaN or a negative number as
    // a float, a large one as an integer).
    let count = (SIZE[0] * SIZE[1]) as usize * texel_bytes;
    let texels: Vec<u8> = (0..count).map(|at| (at * 7 + at / 251) as u8).collect();
    source.write(&title, 0, &texels);
    title.put(TARGET, &vec![0; target.bytes()]);
    title.put(
        TABLE,
        &bytes(&[&target.words()[..], &source.words()].concat()),
    );
    // The table, then the store's and the load's offsets and levels: all 0.
    let user = [TABLE as u32, (TABLE >> 32) as u32, 0, 0, 0, 0, 0, 0];
    let groups = [SIZE[0] / GROUP, SIZE[1] / GROUP, 1];
    let packets = dispatch(hash, &registers, &user, groups);
    let submitted = title.submit(&[packets]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    title
        .submit(&[copy(target.address, OUT)])
        .expect("the copy");
    let found = target.read(&title, 0);
    let wrong = found.iter().zip(&texels).filter(|(a, b)| a != b).count();
    assert_eq!(wrong, 0, "bytes that differ from the source's, of {count}");
}

#[test]
fn a_copy_between_8_8_8_8_uint_images_keeps_every_texel() {
    run(RGBA8_UINT, 4);
}

#[test]
fn a_copy_between_8_8_8_8_sint_images_keeps_every_texel() {
    run(RGBA8_SINT, 4);
}

#[test]
fn a_copy_between_16_16_16_16_uint_images_keeps_every_texel() {
    run(RGBA16_UINT, 8);
}
