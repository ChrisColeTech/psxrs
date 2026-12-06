#![allow(clippy::expect_used)]

//! The PS5's swizzle modes (`tiling::Swizzle`): blocks, offsets inside them, and the layout of
//! a T# in one. GTA VI's first dispatch (`373d02fd`) loads a 1 x 1 `8_8_8_8_UNORM` image and
//! stores a 33 x 33 x 33 `16_16_16_16_FLOAT` volume, both `SW_4KB_S` (mode 5).

use gpu::model::gfx10::descriptors::Image;
use gpu::model::tiling::Swizzle;

const AT: u64 = 0x10_4c34_0000;

/// A T# at `AT`: format, type, swizzle mode, size and depth.
fn words(format: u32, kind: u32, mode: u32, size: (u32, u32), depth: u32) -> [u32; 8] {
    let (width, height) = (size.0 - 1, size.1 - 1);
    [
        (AT >> 8) as u32,
        (AT >> 40) as u32 | format << 20 | (width & 3) << 30,
        width >> 2 | height << 14,
        // Red, green, blue, alpha.
        4 | 5 << 3 | 6 << 6 | 7 << 9 | mode << 20 | kind << 28,
        depth - 1,
        0,
        0,
        0,
    ]
}

#[test]
fn a_4kb_standard_block_has_its_bits_in_order() {
    let thin = Swizzle::new(5, 4, false).expect("SW_4KB_S");
    assert_eq!((thin.block, thin.block_bytes()), ([32, 32, 1], 4096));
    // x0 x1 at bits 2 and 3, y0 y1 y2 at 4 to 6, x2 at 7, then y3 x3 y4 x4.
    let offsets =
        [[1, 0, 0], [0, 1, 0], [4, 0, 0], [0, 8, 0], [31, 31, 0]].map(|at| thin.inside(at));
    assert_eq!(offsets, [4, 16, 128, 256, 4092]);
    let thick = Swizzle::new(5, 8, true).expect("a volume");
    assert_eq!(thick.block, [8, 8, 8]);
    let offsets = [[1, 0, 0], [0, 0, 1], [0, 1, 0], [0, 0, 7]].map(|at| thick.inside(at));
    assert_eq!(offsets, [8, 16, 32, 16 + 128 + 1024]);
    // Display order differs only in some sizes; the XOR modes are thin only.
    let display = Swizzle::new(6, 1, false).expect("SW_4KB_D");
    assert_eq!([[0, 1, 0], [0, 2, 0]].map(|at| display.inside(at)), [16, 8]);
    assert!(Swizzle::new(27, 4, true).is_err());
    assert!(Swizzle::new(6, 4, true).is_err());
}

#[test]
fn gta_vis_first_dispatch_images_have_their_sizes() {
    let image = Image::from_words(words(56, 9, 5, (1, 1), 1)).expect("the 2D image");
    let texture = image.in_memory().expect("swizzled");
    let layout = texture.surface().and_then(|surface| surface.layout());
    assert_eq!(layout.expect("a layout").bytes, 4096);
    let volume = Image::from_words(words(71, 10, 5, (33, 33), 33)).expect("the volume");
    assert_eq!(volume.texture.depth, 33);
    let texture = volume.in_memory().expect("swizzled");
    let layout = texture
        .surface()
        .expect("a surface")
        .layout()
        .expect("a layout");
    // Blocks of 8 x 8 x 8 eight-byte texels: 5 x 5 x 5 of them.
    assert_eq!(layout.bytes, 125 * 4096);
}

#[test]
fn a_swizzled_surface_reads_out_as_rows() {
    let image = Image::from_words(words(56, 9, 5, (40, 36), 1)).expect("a texture");
    let surface = image
        .in_memory()
        .expect("swizzled")
        .surface()
        .expect("a surface");
    let layout = surface.layout().expect("a layout");
    // Two blocks across, two down: each element holds its own x and y.
    assert_eq!(layout.bytes, 4 * 4096);
    let swizzle = Swizzle::new(5, 4, false).expect("SW_4KB_S");
    let mut bytes = vec![0; layout.bytes as usize];
    for y in 0..36_u32 {
        for x in 0..40_u32 {
            let block = u64::from(y / 32 * 2 + x / 32) * 4096;
            let place = (block + swizzle.inside([x, y, 0])) as usize;
            bytes[place..place + 4].copy_from_slice(&[x as u8, y as u8, 0, 0]);
        }
    }
    let rows = surface
        .read_level(&bytes, &layout.levels[0], 0)
        .expect("rows");
    let expected: Vec<u8> = (0..36_u8)
        .flat_map(|y| (0..40_u8).flat_map(move |x| [x, y, 0, 0]))
        .collect();
    assert_eq!(rows, expected);
    // Written back over other bytes, the rows land where they were read from, and the bytes
    // between the elements (past 40 x 36 in the blocks) stay as they were.
    let mut written = vec![0xcc; bytes.len()];
    let level = &layout.levels[0];
    surface
        .write_level(&mut written, level, 0, &rows)
        .expect("written");
    let shown = |bytes: &[u8]| surface.read_level(bytes, level, 0).expect("rows");
    assert_eq!(shown(&written), expected);
    let untouched = written.iter().zip(&bytes).filter(|(it, was)| it != was);
    assert!(untouched.clone().all(|(it, _)| *it == 0xcc));
    assert_eq!(untouched.count(), 4 * 4096 - 40 * 36 * 4);
    let short = surface.write_level(&mut written, level, 0, &rows[4..]);
    assert!(short.is_err(), "a level's texels, all of them");
}

/// Rows read a column's and a row's place once each (the place is the XOR of its x, y and
/// slice parts): every element still comes from `element_offset`'s place, in a 4 KiB mode, a
/// 64 KiB mode with a pipe and bank XOR, a thick volume across several block slices, and a
/// linear surface.
#[test]
fn rows_read_every_element_from_its_own_place() {
    let cases = [
        (words(56, 9, 5, (70, 45), 1), 0),
        (words(56, 9, 27, (300, 140), 1), 0x5a40),
        (words(71, 10, 5, (19, 11), 21), 0),
        // Linear: a row is one copy (GTA VI's video planes, 3840 x 2160 each frame).
        (words(56, 9, 0, (70, 45), 1), 0),
    ];
    for (words, xor) in cases {
        let image = Image::from_words(words).expect("a texture");
        let surface = image
            .in_memory()
            .expect("swizzled")
            .surface()
            .expect("a surface");
        let layout = surface.layout().expect("a layout");
        let bytes: Vec<u8> = (0..layout.bytes)
            .map(|at| ((at * 7) ^ (at >> 8)) as u8)
            .collect();
        let level = &layout.levels[0];
        let size = surface.element_bytes as usize;
        let mut expected = Vec::new();
        for slice in 0..level.slices {
            for y in 0..level.rows {
                for x in 0..level.columns {
                    let place = level.offset + surface.element_offset(level, [x, y, slice], xor);
                    expected.extend_from_slice(&bytes[place as usize..place as usize + size]);
                }
            }
        }
        let rows = surface.read_level(&bytes, level, xor).expect("rows");
        assert_eq!(rows.len(), expected.len());
        assert!(
            rows == expected,
            "mode {}, xor {xor:#x}",
            words[3] >> 20 & 0x1f
        );
    }
}
