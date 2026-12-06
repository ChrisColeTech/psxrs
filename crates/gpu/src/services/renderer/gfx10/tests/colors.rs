#![allow(clippy::expect_used)]

//! Multiple render targets as their registers give them: the slots written, the pixel
//! program's export each one takes (gfx10 compacts them), each slot's own target and blending,
//! and what is refused by name. With no device.

use ash::vk;

use super::super::build::scene::words::*;
use super::super::build::scene::{
    PLACED_AT, SIZE, SOLID_AT, build, build_placed, build_placed_over, rectangle, refused,
};
use crate::model::gfx10::surfaces::Rendered;

/// The colour start of `SOLID`, then `exp mrt0`, `exp mrt1` and `exp mrt2 done vm`, compressed.
const THREE: [u32; 13] = [
    0x7e00_0200,
    0x7e02_0201,
    0x7e04_0202,
    0x7e06_0203,
    0x5e00_0300,
    0x5e02_0702,
    0xf800_040f,
    0x0000_0100,
    0xf800_041f,
    0x0000_0100,
    0xf800_1c2f,
    0x0000_0100,
    0xbf81_0000,
];
const BASE: u64 = 0x2_0000_0000;

/// Slot `slot`'s target: 128 x 64 `8_8_8_8` in colour blocks, of number type `number`, at
/// its own address.
fn slot(slot: u32, number: u32) -> Vec<u32> {
    let (block, address) = (15 * slot, BASE + u64::from(slot) * 0x10_0000);
    let size = (SIZE.0 - 1) << 14 | (SIZE.1 - 1);
    [
        context(0x318 + block, &[(address >> 8) as u32]),
        context(0x390 + slot, &[(address >> 40) as u32]),
        context(0x31c + block, &[0x8028 | number << 8]),
        context(0x3b0 + slot, &[size]),
        context(0x3b8 + slot, &[0x4dc0_0000 | 27 << 14]),
    ]
    .concat()
}

/// A draw of `THREE` with these masks (target, shader) and export formats.
fn draw(masks: (u32, u32), formats: u32, slots: &[(u32, u32)]) -> Vec<Vec<u32>> {
    let mut draw = vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        pixel(PLACED_AT, 9, formats, &[0; 4]),
    ];
    draw.extend(slots.iter().map(|(index, number)| slot(*index, *number)));
    draw.push(context(0x8e, &[masks.0, masks.1]));
    draw
}

fn placed(packets: &[Vec<u32>]) -> Result<Option<super::super::build::Made>, String> {
    build_placed(packets, &program(&THREE, 9))
}

/// GTA VI's n2 draw: slots 0 to 4 bound, 0, 2 and 4 written (`0xf0f0f`), three exports of
/// format 4; slot 0 sRGB. Exports 0, 1 and 2 go to slots 0, 2 and 4, each with its own target,
/// format and blending (slot 2's blend control adds).
#[test]
fn each_written_slot_takes_the_next_export() {
    let slots = [(0, 6), (1, 0), (2, 0), (3, 0), (4, 0)];
    let mut packets = draw((0xf0f0f, 0xf0f0f), 0x444, &slots);
    // Blending uses what slot 2's target held, so it was drawn first.
    let first = placed(&packets).expect("built").expect("pixels");
    let mut rendered = Rendered::default();
    first
        .targets
        .iter()
        .for_each(|target| rendered.add(*target));
    packets.push(context(0x1e2, &[0x4000_0101]));
    let made = build_placed_over(&packets, &program(&THREE, 9), &rendered);
    let made = made.expect("built").expect("pixels");
    let colors = &made.request.colors;
    let found: Vec<(u32, u64)> = colors
        .iter()
        .map(|it| (it.index, it.target.address))
        .collect();
    assert_eq!(
        found,
        [(0, BASE), (1, BASE + 0x20_0000), (2, BASE + 0x40_0000)]
    );
    let formats: Vec<vk::Format> = colors.iter().map(|it| it.target.format).collect();
    let (srgb, unorm) = (vk::Format::R8G8B8A8_SRGB, vk::Format::R8G8B8A8_UNORM);
    assert_eq!(formats, [srgb, unorm, unorm]);
    let blends: Vec<bool> = colors.iter().map(|it| it.blend.enabled).collect();
    assert_eq!(blends, [false, true, false]);
    assert_eq!(colors[1].factors, [vk::BlendFactor::ONE; 4]);
    assert_eq!(made.targets.len(), 3);
}

/// Export N goes to the Nth slot the shader mask has, written or not: with slots 1 and 2
/// exported and only 2 written, export 1 goes to slot 2. An export whose format is 0 makes
/// nothing, and its slot isn't written: `SOLID` exports only to 0, so slot 1 with format 0
/// isn't refused for wanting export 1.
#[test]
fn exports_are_counted_over_the_shader_mask() {
    let outputs = |made: Result<Option<super::super::build::Made>, String>| {
        let made = made.expect("built").expect("pixels");
        let colors = made.request.colors.iter();
        colors
            .map(|it| (it.index, it.target.address))
            .collect::<Vec<_>>()
    };
    let found = outputs(placed(&draw((0xf00, 0xff0), 0x444, &[(1, 0), (2, 0)])));
    assert_eq!(found, [(1, BASE + 0x20_0000)]);
    let mut solid = draw((0xff, 0xff), 0x04, &[(0, 0), (1, 0)]);
    solid[2] = pixel(SOLID_AT, 2, 0x04, &[0; 4]);
    assert_eq!(outputs(build(&solid)), [(0, BASE)]);
}

/// GTA VI's o2 draw writes channels 0x7 of slot 0: each slot's write mask is the channels both
/// masks set, in the standard component order; in a swapped one it is refused by name.
#[test]
fn a_slot_writes_the_channels_both_masks_set() {
    let slots = [(0, 0), (1, 0), (2, 0)];
    let made = placed(&draw((0xf7f, 0xfff), 0x444, &slots));
    let made = made.expect("built").expect("pixels");
    let masks: Vec<u32> = (made.request.colors.iter())
        .map(|it| it.blend.write_mask)
        .collect();
    assert_eq!(masks, [0xf, 0x7, 0xf]);
    let mut swapped = draw((0xf7f, 0xfff), 0x444, &slots);
    swapped.push(context(0x31c + 15, &[0x8028 | 1 << 11]));
    refused(&swapped, &["channels 0x7 of slot 1", "component order 1"]);
}

#[test]
fn what_multiple_targets_cant_be_is_refused_by_name() {
    let mut twice = draw((0xff, 0xff), 0x44, &[(0, 0), (1, 0)]);
    twice.push(context(0x318 + 15, &[(BASE >> 8) as u32]));
    let error = placed(&twice).err().expect("one target twice");
    assert!(error.contains("slots 0 and 1 with one target"), "{error}");
    // `SOLID` exports only to 0: slot 1's export would get nothing.
    let mut solid = draw((0xff, 0xff), 0x44, &[(0, 0), (1, 0)]);
    solid[2] = pixel(SOLID_AT, 2, 0x44, &[0; 4]);
    refused(&solid, &["export 1, which the pixel program doesn't make"]);
    // Colour control mode 0 writes no colour, and there is no depth either.
    let mut off = draw((0xf, 0xf), 0x4, &[(0, 0)]);
    off.push(context(0x202, &[0]));
    let error = placed(&off).err().expect("nothing written");
    assert!(error.contains("neither colour nor depth"), "{error}");
}
