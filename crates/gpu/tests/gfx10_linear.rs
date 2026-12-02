#![allow(clippy::expect_used)]

//! Linear textures in guest memory, drawn by the whole PS5 path. The device tests are opt-in
//! (`PSXRS_VULKAN=1`) and run on physical device 1. Every pixel of each flipped frame is
//! compared. **Each row's padding holds another value,** so a wrong pitch shows.

#[path = "support/gfx10_textured.rs"]
mod textured;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use textured::{indexed, plane, prepare, state_with, texture};
use title::{FREE, SIDE, Title, display, flip};
use words::{context, depth, pixel, rectangles};

const PROGRAM: u64 = 0x7000;
const PADDING: u8 = 0xee;
/// Clamp to edge, and the nearest texel.
const NEAREST: [u32; 4] = [0x92, 0x00ff_f000, 0, 0];
const IDENTITY: u32 = 0xfac;

/// Samples three textures at attribute 0. Their first channels become red, green and blue,
/// and alpha is 1. User words 0 to 23 are the T#s and 24 to 27 the S#. `llvm-mc
/// -mcpu=gfx1013` assembled it.
const PLANES: [u32; 18] = [
    0xbefc_031c, // s_mov_b32 m0, s28
    0xc808_0000,
    0xc809_0001,
    0xc80c_0100,
    0xc80d_0101,
    0xf080_0108, // image_sample v4, v[2:3], s[0:7], s[24:27] dmask:0x1 dim:2D
    0x00c0_0402,
    0xf080_0108, // image_sample v5, v[2:3], s[8:15], s[24:27] dmask:0x1 dim:2D
    0x00c2_0502,
    0xf080_0108, // image_sample v6, v[2:3], s[16:23], s[24:27] dmask:0x1 dim:2D
    0x00c4_0602,
    0xbf8c_3f70,
    0x7e0e_02f2, // v_mov_b32 v7, 1.0
    0x5e00_0b04,
    0x5e02_0f06,
    0xf800_1c0f,
    0x0000_0100,
    0xbf81_0000,
];

type Size = (u32, u32);

/// Rows of `texel` bytes, each padded to 256 bytes.
fn rows<const N: usize>((width, height): Size, texel: impl Fn(u32, u32) -> [u8; N]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for y in 0..height {
        (0..width).for_each(|x| bytes.extend(texel(x, y)));
        bytes.resize(bytes.len().next_multiple_of(256), PADDING);
    }
    bytes
}

/// The texel nearest to pixel `at` of the target, along a side of `size` texels.
fn nearest(at: u32, size: u32) -> u32 {
    (2 * at + 1) * size / (2 * SIDE)
}

/// Draws three textures, as red, green and blue, into the display buffer, and flips it.
fn frame(textures: [[u32; 8]; 3]) -> Vec<Vec<u32>> {
    let user = [textures.as_flattened(), &NEAREST].concat();
    let state = state_with(pixel(PROGRAM, 7, 4, &user));
    let blend = context(0x1e0, &[0x2504_0504]);
    let base = rectangles(SIDE, SIDE);
    vec![base, state, display(), blend, indexed(), flip()]
}

fn title() -> Option<Title> {
    let title = Title::new()?;
    prepare(&title);
    title.put(PROGRAM, &words::program(&PLANES, 7));
    Some(title)
}

fn check(title: &Title, wanted: impl Fn(u32, u32) -> [u8; 3]) {
    for (index, texel) in (0..).zip(title.frame()) {
        let (x, y) = (index % SIDE, index / SIDE);
        let [r, g, b] = wanted(x, y);
        assert_eq!(texel, [r, g, b, 255], "({x}, {y})");
    }
}

/// A made-up picture of one full-size plane and two half-size ones, each with its own pattern,
/// so planes that were swapped, flipped or read with the wrong pitch would show.
#[test]
fn three_planes_of_one_channel_each_land_in_their_own_colour() {
    let Some(title) = title() else { return };
    let (full, half) = ((100, 90), (50, 45));
    let first = |x: u32, y: u32| (2 * x + y / 2) as u8;
    let second = |x: u32, y: u32| (255 - 4 * x - y) as u8;
    let third = |x: u32, y: u32| (3 * y + x / 2 + 40) as u8;
    let places = [FREE, FREE + 0x1_0000, FREE + 0x2_0000];
    title.put(places[0], &rows(full, |x, y| [first(x, y)]));
    title.put(places[1], &rows(half, |x, y| [second(x, y)]));
    title.put(places[2], &rows(half, |x, y| [third(x, y)]));
    let textures = [
        plane(places[0], full),
        plane(places[1], half),
        plane(places[2], half),
    ];
    assert_eq!(title.submit(&frame(textures)), Ok(0));
    check(&title, |x, y| {
        let small = (nearest(x, half.0), nearest(y, half.1));
        [
            first(nearest(x, full.0), nearest(y, full.1)),
            second(small.0, small.1),
            third(small.0, small.1),
        ]
    });
}

/// Each channel of four bytes, zero and one, through each select. The rows are 400 bytes,
/// padded to 512.
#[test]
fn four_channel_rows_are_read_through_every_select() {
    let Some(title) = title() else { return };
    let size = (100, 64);
    let texel = |x: u32, y: u32| [x as u8, y as u8, (200 - x) as u8, (250 - y) as u8];
    title.put(FREE, &rows(size, texel));
    let with = |select: u32| texture(FREE, size, select | IDENTITY & !7, 0);
    for selects in [[4, 5, 6], [7, 0, 1]] {
        assert_eq!(title.submit(&frame(selects.map(with))), Ok(0));
        check(&title, |x, y| {
            let stored = texel(nearest(x, size.0), nearest(y, size.1));
            selects.map(|select| match select {
                0 => 0,
                1 => 255,
                channel => stored[channel as usize - 4],
            })
        });
    }
}

/// The same address is drawn three times: after new bytes, and after one changed texel. Each
/// frame must show what memory held at its own draw.
#[test]
fn a_change_to_the_memory_is_seen_by_the_next_draw() {
    let Some(title) = title() else { return };
    let size = (SIDE, SIDE);
    let textures = [plane(FREE, size); 3];
    for value in [10, 200] {
        title.put(FREE, &rows(size, |_, _| [value]));
        assert_eq!(title.submit(&frame(textures)), Ok(0));
        check(&title, |_, _| [value; 3]);
    }
    let last = FREE + u64::from(SIDE - 1) * 256 + u64::from(SIDE - 1);
    title.put(last, &[77]);
    assert_eq!(title.submit(&frame(textures)), Ok(0));
    let corner = (SIDE - 1, SIDE - 1);
    check(&title, |x, y| [if (x, y) == corner { 77 } else { 200 }; 3]);
}

/// A texture of two compare blocks (512 KB) that the device keeps: drawn again unchanged, then
/// with only its second block changed, then with only its first three rows changed. Each frame
/// must show what memory held at its own draw, in both halves.
#[test]
fn a_change_in_any_block_of_a_kept_texture_is_seen() {
    let Some(title) = title() else { return };
    let size = (1024, 512);
    let half = 0x4_0000;
    title.put(FREE, &rows(size, |_, _| [30]));
    let textures = [plane(FREE, size); 3];
    let row = |y: u32| nearest(y, size.1);
    for _ in 0..2 {
        assert_eq!(title.submit(&frame(textures)), Ok(0));
        check(&title, |_, _| [30; 3]);
    }
    title.put(FREE + half, &vec![90; half as usize]);
    assert_eq!(title.submit(&frame(textures)), Ok(0));
    check(&title, |_, y| [if row(y) >= 256 { 90 } else { 30 }; 3]);
    // Row 2 is the first that a pixel samples.
    title.put(FREE, &rows((1024, 3), |_, _| [150]));
    assert_eq!(title.submit(&frame(textures)), Ok(0));
    let wanted = |y: u32| match row(y) {
        ..=2 => 150,
        at if at >= 256 => 90,
        _ => 30,
    };
    check(&title, |_, y| [wanted(y); 3]);
}

/// Textures that share memory with a target, its HTILE, or the target of the same draw, at
/// either end. One that ends where a target starts is read.
#[test]
fn a_texture_that_shares_any_memory_with_a_target_is_refused() {
    let Some(title) = title() else { return };
    let (depth_at, stencil, htile) = (FREE + 0x2_0000, FREE + 0x3_0000, FREE + 0x4_0000);
    let clear = [
        rectangles(SIDE, SIDE),
        title::rectangle(-1.0, 0.0),
        words::no_color(),
        depth(depth_at, stencil, (SIDE, SIDE), htile),
        words::clears(1.0, 0),
        context(0x200, &[0x777]),
        words::draw(3),
    ];
    assert_eq!(title.submit(&clear), Ok(0));
    let off = [context(0, &[0]), context(0x200, &[0x0070_07b0])].concat();
    let small = (256, 1);
    for (address, named) in [
        (depth_at, "the render target at 0x60000"),
        (stencil + 0xff00, "in the render target at 0x60000"),
        (htile, "in the render target at 0x60000"),
        (htile + 0x7f00, "in the render target at 0x60000"),
        (title::DISPLAY, "in the render target at 0x10000"),
        (title::DISPLAY + 0xff00, "in the render target at 0x10000"),
    ] {
        let mut packets = frame([plane(address, small); 3]);
        packets.insert(0, off.clone());
        let error = title.submit(&packets).expect_err(named);
        assert!(error.detail.contains(named), "{address:#x}: {error}");
    }
    assert!(title.host.last_frame().is_none(), "nothing was flipped");
    for address in [depth_at - 0x100, htile + 0x8000] {
        let mut packets = frame([plane(address, small); 3]);
        packets.insert(0, off.clone());
        assert_eq!(title.submit(&packets), Ok(0), "{address:#x}");
    }
}
