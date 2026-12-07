#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's `9705d097` (`eboot.bin@a3f5dc8`, run p14b's stop: "image_store: the T# at user SGPR
//! s0 has type 9, not 13"), by the whole PS5 path on the device: a thread a texel,
//! `image_store v[0:3], v[4:6], s[0:7] dim:SQ_RSRC_IMG_2D_ARRAY` of the colour in s[8:11] at
//! (x, y, layer), the layer the group's z. The T# is a plain 2D image (type 9), which the
//! instruction addresses as 2D: its layer isn't there to pick another (rps5e `texel_address_
//! inside`), so each texel of the image is the colour. Opt-in: `PSXRS_VULKAN=1` and
//! `PSXRS_GFX10_TITLE=<GTA VI's folder>`.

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

const IMAGE: u64 = FREE + 0x1_0000;
const OUT: u64 = FREE + 0x1000;
const SIDE: u32 = 16;
const COLOR: [f32; 4] = [0.2, 0.4, 0.6, 1.0];
/// 0.2, 0.4, 0.6 and 1 as 8-bit unorm (none is a half: a device rounds those either way).
const BYTES: [u8; 4] = [51, 102, 153, 255];

#[test]
fn a_2d_array_store_through_a_2d_t_sharp_is_a_2d_store() {
    let (Some((code, hash, registers)), Some(title)) = (program("eboot.bin@a3f5dc8"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0x9705_d097);
    title.put(PROGRAM, &words::program(&code, hash));
    let image = TSharp::new(IMAGE, RGBA8_UNORM, TYPE_2D, [SIDE, SIDE, 1]);
    title.put(IMAGE, &vec![0; image.bytes()]);
    let colors = COLOR.map(f32::to_bits);
    let user = [&image.words()[..], &colors, &[0, 0, 0, 0]].concat();
    let groups = [SIDE / 8, SIDE / 8, 1];
    let packets = dispatch(hash, &registers, &user[..12], groups);
    let submitted = title.submit(&[packets]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    title.submit(&[copy(image.address, OUT)]).expect("the copy");
    let found = image.read(&title, 0);
    let wrong = found.as_chunks::<4>().0.iter().filter(|it| **it != BYTES);
    let wrong = wrong.count();
    println!("{} texels, {wrong} wrong", found.len() / 4);
    assert_eq!(wrong, 0);
}
