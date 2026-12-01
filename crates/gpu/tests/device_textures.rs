#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): tiled textures drawn by guest programs through `gpu::Host`
//! (executor, renderer, flip) on physical device 1, and every pixel of the presented frame
//! checked. Each texture's elements are put where `tests/tiling.rs` proves the references
//! put them.

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::Host;
use gpu::model::descriptors::Texture;
use scene::{Memory, OTHER, SCREEN, SIZE, TEXTURES, draw, screen, tile};

const RGBA: u32 = 0xfac;

/// A T#: data and number format, size, word 3 and what it holds besides, word 4's depth.
fn sharp(
    address: u64,
    formats: (u32, u32),
    size: (u32, u32),
    third: u32,
    (pitch, depth): (u32, u32),
) -> [u32; 8] {
    [
        (address >> 8) as u32,
        formats.0 << 20 | formats.1 << 26,
        (size.0 - 1) | (size.1 - 1) << 14,
        third,
        (depth - 1) | (pitch - 1) << 13,
        0,
        0,
        0,
    ]
}

fn host() -> Option<Host> {
    std::env::var_os("PSXRS_VULKAN")?;
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    Some(host)
}

/// Checks every pixel against the texel of a `size` picture that covers its centre.
fn check(found: &[[u8; 3]], size: (u32, u32), wanted: &dyn Fn(u32, u32) -> [u8; 3], what: &str) {
    assert_eq!(found.len(), (SIZE * SIZE) as usize, "{what}: a whole frame");
    for (index, pixel) in (0..).zip(found) {
        let (x, y) = (index % SIZE, index / SIZE);
        let texel = |place: u32, count: u32| (place * 2 + 1) * count / (SIZE * 2);
        let (column, row) = (texel(x, size.0), texel(y, size.1));
        let wanted = wanted(column, row);
        let close = pixel.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(
            close,
            "{what}: ({column}, {row}) is {pixel:?}, not {wanted:?}"
        );
    }
}

/// A BC1 chain in the 2D thin mode: two levels in macro tiles, the rest 1D. Each block is one
/// colour of its level and place.
#[test]
fn a_tiled_bc1_chain_shows_each_of_its_levels() {
    let Some(host) = host() else { return };
    let memory = Memory::new(0x20_0000);
    let third = RGBA | 5 << 16 | 14 << 20 | 1 << 25 | 9 << 28;
    let words = sharp(TEXTURES, (35, 0), (1024, 512), third, (1024, 1));
    let surface = Texture::from_words(words).surface().expect("surface");
    let parts = |level: u32, x: u32, y: u32| [x % 32, y * 7 % 64, level * 5 + x / 32];
    let layout = tile(&memory, TEXTURES, &surface, &|level, x, y, _| {
        let [r, g, b] = parts(level as u32, x, y);
        let color = (r << 11 | g << 5 | b) as u16;
        // Both end colours are the block's and every texel is the first.
        [color.to_le_bytes(), color.to_le_bytes(), [0; 2], [0; 2]].concat()
    });
    let macro_tiled = layout.levels.iter().filter(|level| level.macro_tiled);
    assert_eq!(macro_tiled.count(), 2);
    for (level, place) in (0..).zip(&layout.levels) {
        draw(&host, &memory, SCREEN, words, [level as f32, 0.0]);
        let wanted = |x: u32, y: u32| {
            let [r, g, b] = parts(level, x, y);
            [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2].map(|value| value as u8)
        };
        let size = (place.columns, place.rows);
        check(
            &screen(&host, &memory),
            size,
            &wanted,
            &format!("level {level}"),
        );
    }
}

/// An uncompressed texture in the 2D display mode with swapped channel selects, then the same
/// texture after the game has changed its memory, then changed one texel of it.
#[test]
fn a_changed_texture_is_never_stale_and_selects_apply() {
    let Some(host) = host() else { return };
    let memory = Memory::new(0x10_0000);
    // Blue, green, red and one; 200 texels wide in a pitch of 256.
    let third = 6 | 5 << 3 | 4 << 6 | 1 << 9 | 10 << 20 | 9 << 28;
    let words = sharp(TEXTURES, (10, 0), (200, 100), third, (256, 1));
    let surface = Texture::from_words(words).surface().expect("surface");
    for seed in [0u32, 77] {
        let parts = |x: u32, y: u32| [x ^ seed, y + seed, (x * 3) & 0xff].map(|v| v as u8);
        tile(&memory, TEXTURES, &surface, &|_, x, y, _| {
            let [r, g, b] = parts(x, y);
            vec![r, g, b, 9]
        });
        let wanted = |x: u32, y: u32| {
            let [r, g, b] = parts(x, y);
            [b, g, r]
        };
        // Twice: the second draw uses the kept image.
        for _ in 0..2 {
            draw(&host, &memory, SCREEN, words, [0.0; 2]);
            let found = screen(&host, &memory);
            check(&found, (200, 100), &wanted, &format!("seed {seed}"));
        }
    }
    let level = surface.layout().expect("layout").levels[0];
    let place = surface.element_offset(&level, [199, 99, 0], 0);
    memory.put(TEXTURES + place, &[1, 2, 3, 4]);
    draw(&host, &memory, SCREEN, words, [0.0; 2]);
    let found = screen(&host, &memory);
    assert_eq!(found.last(), Some(&[3, 2, 1]), "one changed texel");
}

/// A 2D array shown from its second layer, a cube's faces and a thick-tiled volume, each read
/// through the program's own image shape.
#[test]
fn layers_faces_and_volumes_are_read_by_their_shape() {
    let Some(host) = host() else { return };
    let memory = Memory::new(0x10_0000);
    let texel = |level: usize, x: u32, y: u32, slice: u32| {
        vec![
            (x * 4) as u8,
            (y * 4 + level as u32) as u8,
            (slice * 16) as u8,
            255,
        ]
    };
    let mode = |mode: u32, levels: u32, kind: u32| {
        RGBA | (levels - 1) << 16 | mode << 20 | u32::from(levels > 1) << 25 | kind << 28
    };
    // (word 3, size, depth, first and last layer, the layer or depth sampled, the level, and
    // the slice that is)
    let cases = [
        (mode(13, 2, 13), 32, 3, 1 | 2 << 13, 1.0, 1, 2, "an array"),
        (
            mode(14, 1, 13),
            128,
            4,
            3 << 13,
            3.0,
            0,
            3,
            "a 2D-tiled array",
        ),
        (mode(13, 2, 11), 16, 1, 5 << 13, 5.0, 1, 5, "a cube"),
        (mode(19, 1, 10), 16, 16, 0, 9.5 / 16.0, 0, 9, "a volume"),
        (mode(13, 1, 10), 16, 8, 0, 6.5 / 8.0, 0, 6, "a thin volume"),
    ];
    for (third, size, depth, layers, coordinate, level, slice, what) in cases {
        let mut words = sharp(TEXTURES, (10, 0), (size, size), third, (size, depth));
        words[5] = layers;
        let surface = Texture::from_words(words).surface().expect("surface");
        let layout = tile(&memory, TEXTURES, &surface, &texel);
        draw(&host, &memory, SCREEN, words, [coordinate, level as f32]);
        let wanted = |x: u32, y: u32| {
            let found = texel(level, x, y, slice);
            [found[0], found[1], found[2]]
        };
        let place = &layout.levels[level];
        let found = screen(&host, &memory);
        check(&found, (place.columns, place.rows), &wanted, what);
    }
}

/// Memory that was a render target and now holds a compressed texture: the texture is shown.
#[test]
fn a_compressed_texture_replaces_the_target_it_overwrote() {
    let Some(host) = host() else { return };
    let memory = Memory::new(0x10_0000);
    let third = RGBA | 13 << 20 | 9 << 28;
    let words = sharp(TEXTURES, (35, 0), (64, 64), third, (64, 1));
    let surface = Texture::from_words(words).surface().expect("surface");
    let fill = |color: u16| {
        tile(&memory, TEXTURES, &surface, &|_, _, _, _| {
            [color.to_le_bytes(), color.to_le_bytes(), [0; 2], [0; 2]].concat()
        });
    };
    let other = TEXTURES + 0x1_0000;
    let mut source = words;
    source[0] = (other >> 8) as u32;
    tile(&memory, other, &surface, &|_, _, _, _| vec![0xff; 8]);
    // Draws white blocks into what becomes the texture's memory, then loads red ones there.
    draw(&host, &memory, TEXTURES, source, [0.0; 2]);
    fill(0xf800);
    draw(&host, &memory, SCREEN, words, [0.0; 2]);
    let red = |_: u32, _: u32| [255, 0, 0];
    check(&screen(&host, &memory), (64, 64), &red, "the new texture");
}

/// A BGRA render target sampled as a texture: a select names a channel by its place in
/// memory, so 6, 5, 4 is the picture as it was drawn and 4, 5, 6 swaps red and blue.
#[test]
fn a_sampled_target_gets_its_descriptors_selects() {
    let Some(host) = host() else { return };
    let memory = Memory::new(0x10_0000);
    let third = RGBA | 13 << 20 | 9 << 28;
    let words = sharp(TEXTURES, (10, 0), (64, 64), third, (64, 1));
    let surface = Texture::from_words(words).surface().expect("surface");
    let parts = |x: u32, y: u32| [x * 4, y * 4, 33].map(|value| value as u8);
    tile(&memory, TEXTURES, &surface, &|_, x, y, _| {
        [&parts(x, y)[..], &[255]].concat()
    });
    draw(&host, &memory, OTHER, words, [0.0; 2]);
    for (selects, order) in [
        (6 | 5 << 3 | 4 << 6 | 7 << 9, [0, 1, 2]),
        (RGBA, [2, 1, 0]),
        (1 | 5 << 6, [3, 4, 1]),
    ] {
        let third = selects | 10 << 20 | 9 << 28;
        let target = sharp(OTHER, (10, 0), (SIZE, SIZE), third, (SIZE, 1));
        draw(&host, &memory, SCREEN, target, [0.0; 2]);
        let wanted = |x: u32, y: u32| {
            let [r, g, b] = parts(x, y);
            // Three is the select for one, four the one for zero.
            let channels = [r, g, b, 255, 0];
            order.map(|channel| channels[channel])
        };
        let what = format!("selects {selects:#x}");
        check(&screen(&host, &memory), (64, 64), &wanted, &what);
    }
}
