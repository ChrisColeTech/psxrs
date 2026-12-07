#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's `8bf45af5` (`shaders.rpf@8e8a7c6`, run p7's stop: "coordinate 1 of an image store
//! through binding 1 may wrap"), a hole-filling filter, by the whole PS5 path on the device
//! (`shader`'s `model/masked_loads.rs`: its neighbour loads of the image it stores to are used
//! only where the mask marks a texel valid, and it stores only where the mask marks one a hole,
//! so no store meets a load that matters). A 16 x 16 `8_8_8_8_UNORM` image whose valid texels
//! (the mask's bit set) are one colour and whose holes are zero, filled in place: every valid
//! texel stays, every hole is zero or the colour (the average of valid neighbours of one
//! colour), and some holes are filled, in two runs that give the same image.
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
const MASK: u64 = FREE + 0x1_0000;
const IMAGE: u64 = FREE + 0x2_0000;
const SIDE: usize = 16;
const COLOR: [u8; 4] = [200, 100, 50, 255];
/// The T# of the mask's: 32-bit unsigned texels, bit 0 the mask's.
const BIT: u32 = 0;

fn valid(x: usize, y: usize) -> bool {
    !(x + 2 * y).is_multiple_of(5)
}

#[test]
fn the_hole_filter_runs_and_keeps_every_valid_texel() {
    let (Some((code, hash, registers)), Some(title)) =
        (program("shaders.rpf@8e8a7c6"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0x8bf4_5af5);
    title.put(PROGRAM, &words::program(&code, hash));
    let side = [SIDE as u32, SIDE as u32, 1];
    let mask = TSharp::new(MASK, R32_UINT, TYPE_2D, side);
    let image = TSharp::new(IMAGE, RGBA8_UNORM, TYPE_2D, side);
    let cells = || (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
    let bits: Vec<u32> = cells()
        .map(|(x, y)| u32::from(valid(x, y)) << BIT)
        .collect();
    // The table: the mask's T#, the image's, then a pointer to the constants the program reads
    // (its limit at +0x10, the mask's bit number at +0x74).
    let table = [&mask.words()[..], &image.words(), &[CONSTANTS as u32, 0]].concat();
    title.put(TABLE, &bytes(&table));
    let mut constants = vec![0u32; 0x20];
    (constants[0x10 / 4], constants[0x74 / 4]) = (SIDE as u32, BIT);
    title.put(CONSTANTS, &bytes(&constants));
    let user = [0, 0, TABLE as u32, (TABLE >> 32) as u32];
    let groups = [SIDE as u32 / 8, SIDE as u32 / 8, 1];
    let mut images = Vec::new();
    for run in 0..2 {
        mask.write(&title, 0, &bytes(&bits));
        let texels: Vec<u8> = cells()
            .flat_map(|(x, y)| if valid(x, y) { COLOR } else { [0; 4] })
            .collect();
        image.write(&title, 0, &texels);
        let packets = dispatch(hash, &registers, &user, groups);
        let submitted = title.submit(&[packets]);
        submitted.unwrap_or_else(|error| panic!("run {run}: {error}"));
        title.submit(&[copy(image.address, OUT)]).expect("the copy");
        images.push(image.read(&title, 0));
    }
    let found = &images[0];
    let (mut kept, mut filled, mut wrong) = (0, 0, 0);
    for ((x, y), texel) in cells().zip(found.as_chunks::<4>().0) {
        match (valid(x, y), *texel == COLOR, *texel == [0; 4]) {
            (true, true, _) => kept += 1,
            (false, true, _) => filled += 1,
            (false, _, true) => {}
            _ => {
                wrong += 1;
                println!("texel ({x}, {y}): {texel:?}");
            }
        }
    }
    println!("{kept} valid kept, {filled} holes filled, {wrong} wrong");
    assert_eq!(wrong, 0);
    assert!(filled > 0, "no hole was filled");
    assert_eq!(images[0], images[1], "two runs differ");
}
