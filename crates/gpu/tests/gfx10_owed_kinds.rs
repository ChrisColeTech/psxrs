#![allow(clippy::expect_used)]

//! The T# kinds a kept table once left null until built: what each is now (a layout, a kind no
//! binding reads, or a refusal with its reason). There is no device.

#[path = "support/gfx10_textured.rs"]
mod textured;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use gpu::model::gfx10::descriptors::Image;
use textured::texture;

const AT: u64 = 0x8_be7f_9d00;
const IDENTITY: u32 = 0xfac;
const SIZE: (u32, u32) = (64, 64);
const TYPE: u32 = 28;

fn of_type(mut words: [u32; 8], kind: u32) -> [u32; 8] {
    words[3] = words[3] & !(0xf << TYPE) | kind << TYPE;
    words
}

/// A multisampled image holds log2 of its samples in its last level and its last mip: it is
/// read as its own kind, which no binding takes. With all levels 0 it is a plain 2D image.
#[test]
fn a_multisampled_image_is_its_own_kind() {
    let plain = of_type(texture(AT, SIZE, IDENTITY, 0), 14);
    let image = Image::from_words(plain).expect("a plain 2D image");
    assert_eq!(image.texture.kind, 9);
    let mut samples = plain;
    (samples[3], samples[5]) = (samples[3] | 2 << 16, samples[5] | 2 << 4);
    let image = Image::from_words(samples).expect("four samples");
    assert_eq!(image.texture.kind, 14);
    let error = image.in_memory().expect("swizzled").surface();
    let error = error.expect_err("no texture surface").to_string();
    assert!(error.contains("type 14"), "{error}");
    // A last level that the mips don't match, and an array, are refused with their words.
    let mut mismatched = samples;
    mismatched[5] &= !(0xf << 4);
    let error = Image::from_words(mismatched).expect_err("mismatch");
    assert!(error.contains("multisampled"), "{error}");
    let error = Image::from_words(of_type(samples, 15)).expect_err("an array");
    assert!(error.contains("multisampled"), "{error}");
}

/// A cube is an array of its faces, at least six from its first.
#[test]
fn a_cube_is_an_array_of_faces() {
    let cube = of_type(texture(AT, SIZE, IDENTITY, 0), 11);
    let image = Image::from_words(cube).expect("a cube");
    assert_eq!((image.texture.kind, image.texture.last_layer), (13, 5));
    // A cube array of two: twelve faces, depth field 0xb.
    let mut two = cube;
    two[4] = 0xb;
    let image = Image::from_words(two).expect("two cubes");
    assert_eq!(image.texture.last_layer, 11);
    let surface = image.in_memory().expect("swizzled").surface();
    assert_eq!(surface.expect("a surface").layers, 12);
    let mut oblong = cube;
    oblong[2] += 1 << 14;
    let error = Image::from_words(oblong).expect_err("not square");
    assert!(error.contains("not square"), "{error}");
}

/// A volume in a render or depth mode is a stack of thin slices, each holding the chain; in
/// the others its blocks are thick, and a mode without a thick rule is refused by name.
#[test]
fn a_volume_in_swizzle_mode_27_is_thin_slices() {
    let mut words = texture(AT, SIZE, IDENTITY, 27);
    (words[3], words[4]) = (words[3] & 0x0fff_ffff | 10 << 28, 7);
    let image = Image::from_words(words).expect("a volume");
    let surface = image.in_memory().expect("swizzled").surface();
    let layout = surface.expect("a surface").layout().expect("a layout");
    // One 64 KiB block of 128 x 128 four-byte texels a slice.
    let slab = 1 << 16;
    assert_eq!((layout.levels[0].slices, layout.bytes), (8, 8 * slab));
    let thick = texture(AT, SIZE, IDENTITY, 13);
    let thick = of_type(thick, 10);
    let image = Image::from_words(thick).expect("a volume");
    let surface = image.in_memory().expect("swizzled").surface();
    let error = surface.expect("a surface").layout().expect_err("no rule");
    assert!(error.to_string().contains("swizzle mode 13"), "{error}");
}

/// Every level of a linear volume's chain reads back what was put in it, where the layout
/// says, and the levels do not overlap.
#[test]
fn a_linear_volume_reads_back_what_was_written() {
    let mut words = texture(AT, (8, 4), IDENTITY, 0);
    (words[3], words[4]) = (words[3] & 0x0fff_ffff | 10 << 28 | 3 << 16, 3);
    words[5] |= 3 << 4;
    let image = Image::from_words(words).expect("a volume");
    let surface = image
        .in_memory()
        .expect("linear")
        .surface()
        .expect("surface");
    let layout = surface.layout().expect("a layout");
    let mut memory = vec![0_u8; layout.bytes as usize];
    for (index, level) in layout.levels.iter().enumerate() {
        let count = (level.columns * level.rows * level.slices) as usize * 4;
        let texels: Vec<u8> = (0..count).map(|it| (it + index * 50) as u8).collect();
        surface
            .write_level(&mut memory, level, 0, &texels)
            .expect("written");
        assert_eq!(surface.read_level(&memory, level, 0).expect("read"), texels);
    }
    for (index, level) in layout.levels.iter().enumerate() {
        let count = (level.columns * level.rows * level.slices) as usize * 4;
        let texels: Vec<u8> = (0..count).map(|it| (it + index * 50) as u8).collect();
        let read = surface.read_level(&memory, level, 0).expect("read");
        assert_eq!(read, texels, "level {index} was overwritten");
    }
}

/// p4: GTA VI stores to a 2048 x 2048 image as 8_8_8_8 UINT and a draw samples it as SRGB: the
/// device's image is viewed in the T#'s number type; another data format or size is refused.
#[test]
fn a_stored_8_8_8_8_image_is_read_in_any_of_its_number_types() {
    use gpu::model::gfx10::stored_images::StoredImage;
    let number = |number: u32| {
        let mut words = texture(AT, SIZE, IDENTITY, 27);
        words[1] = words[1] & !(0x1ff << 20) | [56, 57, 60, 61, 130][number as usize] << 20;
        Image::from_words(words)
            .expect("a T#")
            .in_memory()
            .expect("swizzled")
    };
    // Formats 56 (UNORM), 57 (SNORM), 60 (UINT), 61 (SINT) and 130 (SRGB).
    let stored = StoredImage {
        texture: number(2),
        bytes: 1 << 16,
    };
    for read in [0, 1, 3, 4] {
        assert_eq!(stored.refuses(&number(read)), None, "read as {read}");
    }
    let mut wider = number(4);
    wider.width += 1;
    assert!(stored.refuses(&wider).is_some(), "another size");
    let mut other = number(4);
    other.data_format = 4;
    assert!(stored.refuses(&other).is_some(), "another data format");
}

/// A linear block-compressed texture's rows are rows of blocks, padded to 256 bytes.
#[test]
fn a_linear_block_format_is_rows_of_blocks() {
    let mut words = texture(AT, (100, 64), IDENTITY, 0);
    // BC1 UNORM (format 169): 8-byte blocks of 4 x 4 texels.
    words[1] = words[1] & !(0x1ff << 20) | 169 << 20;
    let image = Image::from_words(words).expect("a BC1 texture");
    let surface = image.in_memory().expect("linear").surface();
    let layout = surface.expect("a surface").layout().expect("a layout");
    // 25 blocks a row, padded to 32 blocks of 8 bytes; 16 rows of blocks.
    assert_eq!((layout.levels[0].pitch, layout.bytes), (32, 32 * 8 * 16));
}
