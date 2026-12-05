#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's 1D images, 1D arrays and 2D arrays in dispatches, by the whole PS5 path (the AGC
//! submit call, `DISPATCH_DIRECT`, the translator, the dispatch's check and the device), with
//! the stored texels read back and checked.
//!
//! - `eboot.bin@a3f4738` (hash `03150fae`): `image_load` of a 1D image's texel and
//!   `image_store` of it into another, a thread a texel; the T#s in user data (store, load).
//! - `eboot.bin@a3f5c98` (hash `0ea567bb`): `image_store` of a colour from user data into a 1D
//!   array, a thread a texel, a group's y its layer.
//! - `shaders.rpf@eaf206a` (hash `f13eb8c1`): the level filter of `gfx10_dispatch_samplers.rs`
//!   over 2D arrays, a group's z its layer.
//!
//! A 1D image is linear on the console (the address library takes only linear, Z and R modes
//! for one). Opt-in: `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<GTA VI's folder>`.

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
const TARGET: u64 = FREE + 0x6_0000;
const POISON: u8 = 0xcc;

fn linear(texture: TSharp) -> TSharp {
    TSharp {
        swizzle: 0,
        ..texture
    }
}

fn texels(count: u32, texel: impl Fn(u32) -> [f32; 4]) -> Vec<u8> {
    let all = (0..count).flat_map(texel);
    all.flat_map(f32::to_le_bytes).collect()
}

/// Runs `name` (whose hash is `hash`) with these user words over `groups`.
fn run(title: &Title, name: &str, hash: u32, user: &[u32], groups: [u32; 3]) -> bool {
    let Some((code, found, registers)) = program(name) else {
        println!("skipped: set PSXRS_GFX10_TITLE");
        return false;
    };
    assert_eq!(found, hash, "{name}");
    title.put(PROGRAM, &words::program(&code, hash));
    let submitted = title.submit(&[dispatch(hash, &registers, user, groups)]);
    submitted.unwrap_or_else(|error| panic!("{name}: {error}"));
    true
}

/// The target's level 0 after a copy reads its memory.
fn stored(title: &Title, target: TSharp) -> Vec<f32> {
    title
        .submit(&[copy(target.address, OUT)])
        .expect("the copy");
    floats(&target.read(title, 0))
}

#[test]
fn a_1d_image_is_copied_texel_by_texel() {
    let Some(title) = Title::new() else { return };
    let source = linear(TSharp::new(SOURCE, RGBA32_FLOAT, TYPE_1D, [256, 1, 1]));
    let target = linear(TSharp::new(TARGET, RGBA32_FLOAT, TYPE_1D, [256, 1, 1]));
    let values = texels(256, |x| [x as f32, 1.0 / (x as f32 + 1.0), -2.0, 0.25]);
    source.write(&title, 0, &values);
    title.put(TARGET, &vec![POISON; target.bytes()]);
    let user = [&target.words()[..], &source.words()].concat();
    if !run(&title, "eboot.bin@a3f4738", 0x0315_0fae, &user, [4, 1, 1]) {
        return;
    }
    assert_eq!(stored(&title, target), floats(&values), "the copy");
}

#[test]
fn a_1d_array_is_cleared_layer_by_layer() {
    let Some(title) = Title::new() else { return };
    let target = linear(TSharp::new(
        TARGET,
        RGBA32_FLOAT,
        TYPE_1D_ARRAY,
        [128, 1, 4],
    ));
    title.put(TARGET, &vec![POISON; target.bytes()]);
    let colour = [0.5f32, -1.0, 8.0, 1.0];
    let user = [&target.words()[..], &colour.map(f32::to_bits)].concat();
    if !run(&title, "eboot.bin@a3f5c98", 0x0ea5_67bb, &user, [2, 4, 1]) {
        return;
    }
    let found = stored(&title, target);
    assert_eq!(found.len(), 128 * 4 * 4, "four layers of 128 texels");
    assert!(
        found.chunks(4).all(|it| it == colour),
        "every texel of every layer"
    );
}

#[test]
fn a_2d_array_is_filtered_layer_by_layer() {
    let Some(title) = Title::new() else { return };
    let source = TSharp::new(SOURCE, RGBA32_FLOAT, TYPE_2D_ARRAY, [64, 64, 3]);
    let target = TSharp::new(TARGET, RGBA32_FLOAT, TYPE_2D_ARRAY, [32, 32, 3]);
    let texel = |index: u32| {
        let (x, y, layer) = (index % 64, index / 64 % 64, index / 4096);
        [x as f32, y as f32, layer as f32, 1.0]
    };
    source.write(&title, 0, &texels(64 * 64 * 3, texel));
    title.put(TARGET, &vec![POISON; target.bytes()]);
    let constants = [CONSTANTS as u32, (CONSTANTS >> 32) as u32];
    let table = [&source.words()[..], &target.words(), &constants].concat();
    title.put(TABLE, &bytes(&table));
    let scale = (1.0f32 / 32.0).to_bits();
    title.put(CONSTANTS, &bytes(&[scale, scale, 0, 0]));
    let user = [TABLE as u32, (TABLE >> 32) as u32];
    if !run(&title, "shaders.rpf@eaf206a", 0xf13e_b8c1, &user, [4, 4, 3]) {
        return;
    }
    let found = stored(&title, target);
    let mut wrong = 0;
    for (index, texel) in (0u32..).zip(found.chunks(4)) {
        let (x, y, layer) = (index % 32, index / 32 % 32, index / 1024);
        let expected = [
            2.0 * x as f32 + 0.5,
            2.0 * y as f32 + 0.5,
            layer as f32,
            1.0,
        ];
        wrong += usize::from(texel != expected);
    }
    assert_eq!(wrong, 0, "texels not their layer's 2 x 2 averages");
}
