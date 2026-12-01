#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a texture sampled through anisotropic S#s by a guest program,
//! through `gpu::Host` on physical device 1, and every pixel of the frame checked.

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::Host;
use gpu::model::descriptors::Texture;
use scene::{Memory, SCREEN, SIZE, TEXTURES, draw_with, own_level, screen, tile};

/// A texture four texels wide and one high a pixel, each level one colour. Without anisotropy
/// the level is the longer side's (2). A ratio of four to one takes four samples along it of
/// level 0, two to one two of level 1, and a greater ratio needs no more than the four. The
/// point form (2) and one anisotropic filter of the two do the same as both bilinear (3).
#[test]
fn an_anisotropic_sampler_reads_the_shorter_sides_level() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let memory = Memory::new(0x40_0000);
    // BC1 in the 1D thin mode, with three levels.
    let third = 0xfac | 2 << 16 | 13 << 20 | 1 << 25 | 9 << 28;
    let (wide, high) = (SIZE * 4, SIZE);
    let size = (wide - 1) | (high - 1) << 14;
    let words = [
        (TEXTURES >> 8) as u32,
        35 << 20,
        size,
        third,
        (wide - 1) << 13,
        0,
        0,
        0,
    ];
    let surface = Texture::from_words(words).surface().expect("surface");
    let colors: [u16; 3] = [0xf800, 0x07e0, 0x001f];
    tile(&memory, TEXTURES, &surface, &|level, _, _, _| {
        let color = colors[level].to_le_bytes();
        [color, color, [0; 2], [0; 2]].concat()
    });
    let shown = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    // (the ratio's number, the magnifying and minifying filters, the level read)
    let cases = [
        (4, 1, 1, 2),
        (0, 3, 3, 2),
        (1, 3, 3, 1),
        (2, 3, 3, 0),
        (4, 3, 3, 0),
        (2, 2, 2, 0),
        (2, 1, 3, 0),
    ];
    for (ratio, magnify, minify, level) in cases {
        let filters = magnify << 20 | minify << 22 | 1 << 26;
        let sampler = [0x92 | ratio << 9, 0xfff << 12, filters, 0];
        draw_with(&host, &memory, SCREEN, (words, sampler), &own_level());
        let found = screen(&host, &memory);
        assert_eq!(found.len(), (SIZE * SIZE) as usize, "a whole frame");
        let wrong = found.iter().filter(|pixel| **pixel != shown[level]);
        let what = format!("ratio {ratio}, filters {magnify} and {minify}");
        assert_eq!(wrong.count(), 0, "{what}: not all of it is level {level}");
    }
}
