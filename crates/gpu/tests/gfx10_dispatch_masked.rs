#![allow(clippy::expect_used, clippy::panic)]

//! Loads of a stored image that no store can meet, on the device, by the whole PS5 path (the
//! AGC submit call, `DISPATCH_DIRECT`, the translator, the dispatch's check and the device):
//! `shader`'s `gfx10_masked_loads` program, GTA VI's `8bf45af5` in little. A thread loads its
//! right neighbour of the image it stores to and the mask's bit for that neighbour, keeps the
//! texel where the bit is set, and stores to its own texel only where its mask bit is clear.
//! A hole takes its right neighbour's texel if that one is valid, else 0 (the last column's
//! neighbour is outside the image, which loads as 0); a valid texel stays. Every texel of the
//! 8 x 8 image against that. `llvm-mc -mcpu=gfx1013` assembled the words. Opt-in:
//! `PSXRS_VULKAN=1`.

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

const CODE: [u32; 24] = [
    0x7e08_0300, // v_mov_b32 v4, v0
    0x7e0a_0301, // v_mov_b32 v5, v1
    0x4a0c_0881, // v_add_nc_u32 v6, 1, v4
    0x7e0e_0305, // v_mov_b32 v7, v5
    0xf000_0f08, // image_load v[8:11], v[6:7], s[8:15] dmask:0xf dim:2D
    0x0002_0806,
    0xf000_0108, // image_load v12, v[6:7], s[0:7] dmask:0x1 dim:2D
    0x0000_0c06,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x3618_1810, // v_and_b32 v12, s16, v12
    0x7d8a_1880, // v_cmp_ne_u32 vcc, 0, v12
    0x0210_1080, // v_cndmask_b32 v8, 0, v8, vcc
    0x0212_1280, // v_cndmask_b32 v9, 0, v9, vcc
    0x0214_1480, // v_cndmask_b32 v10, 0, v10, vcc
    0x0216_1680, // v_cndmask_b32 v11, 0, v11, vcc
    0xf000_0108, // image_load v13, v[4:5], s[0:7] dmask:0x1 dim:2D
    0x0000_0d04,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x361a_1a10, // v_and_b32 v13, s16, v13
    0x7d84_1a80, // v_cmp_eq_u32 vcc, 0, v13
    0xbe94_246a, // s_and_saveexec_b64 s[20:21], vcc
    0xf020_0f08, // image_store v[8:11], v[4:5], s[8:15] dmask:0xf dim:2D
    0x0002_0804,
    0xbf81_0000, // s_endpgm
];
const HASH: u32 = 0x3c4d_5e6f;
/// A group of 8 x 8 threads, the float mode every program has, 20 user words, the group's and
/// the thread's numbers on every axis.
const REGISTERS: [(u32, u32); 5] = [
    (0x207, 8),
    (0x208, 8),
    (0x209, 1),
    (0x212, 0x002c_0000),
    (0x213, 0x13a8),
];
const MASK: u64 = FREE + 0x1_0000;
const IMAGE: u64 = FREE + 0x2_0000;
const OUT: u64 = FREE + 0x1000;
const SIDE: usize = 8;

fn valid(x: usize, y: usize) -> bool {
    !(x + y).is_multiple_of(3)
}

fn own(x: usize, y: usize) -> f32 {
    (x + 10 * y + 1) as f32
}

#[test]
fn a_hole_takes_its_valid_neighbour_and_nothing_else_changes() {
    let Some(title) = Title::new() else {
        return;
    };
    title.put(PROGRAM, &words::program(&CODE, HASH));
    let side = [SIDE as u32, SIDE as u32, 1];
    let mask = TSharp::new(MASK, R32_UINT, TYPE_2D, side);
    let image = TSharp::new(IMAGE, R32_FLOAT, TYPE_2D, side);
    let cells = || (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
    let bits: Vec<u32> = cells().map(|(x, y)| u32::from(valid(x, y))).collect();
    mask.write(&title, 0, &bytes(&bits));
    let before: Vec<f32> = cells()
        .map(|(x, y)| if valid(x, y) { own(x, y) } else { 0.0 })
        .collect();
    let before: Vec<u32> = before.iter().map(|it| it.to_bits()).collect();
    image.write(&title, 0, &bytes(&before));
    let user = [&mask.words()[..], &image.words(), &[1, 0, 0, 0]].concat();
    let packets = dispatch(HASH, &REGISTERS, &user, [1, 1, 1]);
    let submitted = title.submit(&[packets]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    title.submit(&[copy(image.address, OUT)]).expect("the copy");
    let found = floats(&image.read(&title, 0));
    let mut wrong = 0;
    for ((x, y), found) in cells().zip(found) {
        let neighbour = x + 1 < SIDE && valid(x + 1, y);
        let wanted = match (valid(x, y), neighbour) {
            (true, _) => own(x, y),
            (false, true) => own(x + 1, y),
            (false, false) => 0.0,
        };
        if found != wanted {
            wrong += 1;
            println!("texel ({x}, {y}): {found}, not {wanted}");
        }
    }
    println!("{} texels, {wrong} wrong", SIDE * SIDE);
    assert_eq!(wrong, 0);
}
