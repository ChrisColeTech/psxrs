#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's `60711e70` (`shaders.rpf@eaf7ee9`, run p16's stop: `v_readlane_b32` of a computed
//! value), a four-level downsample of groups of 8 x 8 threads in one wave of 64, by the whole
//! PS5 path on the device. The table: the source T# at `+0`, the level 3 target at `+0x20`,
//! level 2 at `+0x40`, level 1 at `+0x60`, level 0 at `+0x80` and a pointer at `+0xa0` to the
//! scale, the scale and the sample's level. Each thread samples the 64 x 64 source at its
//! texel's centre (bilinear: the four texels of its 2 x 2 block) and stores that at level 0;
//! the sums of its quad, of rows of 16 lanes (`v_permlanex16_b32`) and of lanes 0, 4, 32 and 36
//! (`v_readlane_b32`, read into scalars) are the box means the other levels store: level 1 at
//! (x / 2, y / 2), level 2 at (x / 4, y / 4), level 3 at (x / 8, y / 8), one texel a group.
//!
//! The expectation is the box mean of the threads' samples over the 2, 4 and 8 square each
//! texel covers. It is not a model of the program's lanes: if a lane read, a permutation or a
//! sum went to the wrong lane, the means would not come out. Each level's texel is stored by
//! every thread it covers (a joint store, `dispatch_texels.rs`); they all hold the mean, so the
//! order of the writes doesn't show. Opt-in: `PSXRS_VULKAN=1` and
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

const TABLE: u64 = FREE;
const CONSTANTS: u64 = FREE + 0x1000;
const OUT: u64 = FREE + 0x2000;
const SOURCE: u64 = FREE + 0x1_0000;
const TARGETS: u64 = FREE + 0x4_0000;
const POISON: u8 = 0xcc;
const SIDE: usize = 32;

/// Source texel (x, y): x, y, x times y over 64, and 1.
fn source_texel(x: usize, y: usize) -> [f32; 4] {
    let (x, y) = (x as f32, y as f32);
    [x, y, x * y / 64.0, 1.0]
}

/// The thread's sample: the bilinear mean of its 2 x 2 block of the source.
fn sample(x: usize, y: usize) -> [f32; 4] {
    let block =
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| source_texel(2 * x + dx, 2 * y + dy));
    std::array::from_fn(|c| block.iter().map(|texel| texel[c]).sum::<f32>() / 4.0)
}

fn texels(side: usize, texel: impl Fn(usize, usize) -> [f32; 4]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for y in 0..side {
        for x in 0..side {
            bytes.extend(texel(x, y).iter().flat_map(|it| it.to_le_bytes()));
        }
    }
    bytes
}

fn read(title: &Title, target: TSharp) -> Vec<[f32; 4]> {
    title
        .submit(&[copy(target.address, OUT)])
        .expect("the copy");
    floats(&target.read(title, 0)).as_chunks::<4>().0.to_vec()
}

/// The mean of the samples of the `span` square of threads at texel (x, y) of a level.
fn mean(span: usize, x: usize, y: usize) -> [f32; 4] {
    let mut sum = [0.0f32; 4];
    for ty in y * span..(y + 1) * span {
        for tx in x * span..(x + 1) * span {
            let texel = sample(tx, ty);
            sum = std::array::from_fn(|c| sum[c] + texel[c]);
        }
    }
    sum.map(|it| it / (span * span) as f32)
}

fn near(found: [f32; 4], wanted: [f32; 4]) -> bool {
    let close =
        |(found, wanted): (f32, f32)| (found - wanted).abs() <= 1e-4 * wanted.abs().max(1.0);
    found.into_iter().zip(wanted).all(close)
}

#[test]
fn the_four_level_downsample_runs_and_reads_the_lanes_it_should() {
    let (Some((code, hash, registers)), Some(title)) =
        (program("shaders.rpf@eaf7ee9"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0x6071_1e70);
    title.put(PROGRAM, &words::program(&code, hash));
    let source = TSharp::new(SOURCE, RGBA32_FLOAT, TYPE_2D, [64, 64, 1]);
    // Level 0 is 32 x 32, then 16, 8 and 4: one T# each, 0x1_0000 apart.
    let target = |level: usize| {
        let side = (SIDE >> level) as u32;
        let address = TARGETS + level as u64 * 0x1_0000;
        TSharp::new(address, RGBA32_FLOAT, TYPE_2D, [side, side, 1])
    };
    let targets: Vec<TSharp> = (0..4).map(target).collect();
    for it in &targets {
        title.put(it.address, &vec![POISON; it.bytes()]);
    }
    source.write(&title, 0, &texels(64, source_texel));
    let constants = [CONSTANTS as u32, (CONSTANTS >> 32) as u32];
    let table = [
        &source.words()[..],
        &targets[3].words(),
        &targets[2].words(),
        &targets[1].words(),
        &targets[0].words(),
        &constants,
    ]
    .concat();
    title.put(TABLE, &bytes(&table));
    let scale = (1.0f32 / SIDE as f32).to_bits();
    title.put(CONSTANTS, &bytes(&[scale, scale, 0f32.to_bits(), 0]));
    let user = [TABLE as u32, (TABLE >> 32) as u32];
    let groups = [SIDE as u32 / 8, SIDE as u32 / 8, 1];
    let submitted = title.submit(&[dispatch(hash, &registers, &user, groups)]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    let mut wrong = [0usize; 4];
    for (level, wrong) in wrong.iter_mut().enumerate() {
        let found = read(&title, targets[level]);
        let side = SIDE >> level;
        for (index, texel) in found.iter().enumerate() {
            let (x, y) = (index % side, index / side);
            let wanted = mean(1 << level, x, y);
            if !near(*texel, wanted) {
                if *wrong < 3 {
                    println!("level {level} ({x}, {y}): {texel:?}, not {wanted:?}");
                }
                *wrong += 1;
            }
        }
        println!("level {level}: {} texels, {wrong} wrong", found.len());
    }
    assert_eq!(wrong, [0; 4]);
}

/// GTA VI's own dispatch (run p17, 673 s): five T#s that are views of one surface, the source
/// at level 3 and the targets at levels 7, 6, 5 and 4, in one dispatch of 32 x 32 threads (the
/// size of level 4). The device keeps the surface whole and binds each view's level.
#[test]
fn five_views_of_one_surface_are_a_source_and_four_targets() {
    let (Some((code, hash, registers)), Some(title)) =
        (program("shaders.rpf@eaf7ee9"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    title.put(PROGRAM, &words::program(&code, hash));
    let surface = TSharp::new(SOURCE, RGBA32_FLOAT, TYPE_2D, [512, 512, 1]).levels(8);
    title.put(SOURCE, &vec![POISON; surface.bytes()]);
    surface.write(&title, 3, &texels(64, source_texel));
    let constants = [CONSTANTS as u32, (CONSTANTS >> 32) as u32];
    let table = [
        &surface.shown(3).words()[..],
        &surface.shown(7).words(),
        &surface.shown(6).words(),
        &surface.shown(5).words(),
        &surface.shown(4).words(),
        &constants,
    ]
    .concat();
    title.put(TABLE, &bytes(&table));
    let scale = (1.0f32 / SIDE as f32).to_bits();
    title.put(CONSTANTS, &bytes(&[scale, scale, 0f32.to_bits(), 0]));
    let user = [TABLE as u32, (TABLE >> 32) as u32];
    let groups = [SIDE as u32 / 8, SIDE as u32 / 8, 1];
    let submitted = title.submit(&[dispatch(hash, &registers, &user, groups)]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    title
        .submit(&[copy(surface.address, OUT)])
        .expect("the copy");
    let mut wrong = [0usize; 4];
    for (index, wrong) in wrong.iter_mut().enumerate() {
        let found = floats(&surface.read(&title, 4 + index));
        let found = found.as_chunks::<4>().0;
        let side = SIDE >> index;
        for (at, texel) in found.iter().enumerate() {
            let (x, y) = (at % side, at / side);
            if !near(*texel, mean(1 << index, x, y)) {
                *wrong += 1;
            }
        }
        println!("level {}: {} texels, {wrong} wrong", 4 + index, found.len());
    }
    // The source level and the levels below it are as they were.
    let level3 = floats(&surface.read(&title, 3));
    assert_eq!(level3, floats(&texels(64, source_texel)), "level 3");
    for level in 0..3 {
        let bytes = surface.read(&title, level);
        let changed = bytes.iter().filter(|byte| **byte != POISON).count();
        println!("level {level}: {changed} bytes changed");
        assert_eq!(changed, 0, "level {level}");
    }
    assert_eq!(wrong, [0; 4]);
}
