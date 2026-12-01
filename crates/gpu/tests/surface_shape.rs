#![allow(clippy::expect_used)]

use gpu::model::{fit, single_texel};
use gpu::{DisplayFormat, SurfaceShape};

#[test]
fn a_picture_fits_centred_keeping_its_shape() {
    assert_eq!(fit((1920, 1080), (1280, 720)), (0, 0, 1280, 720));
    assert_eq!(fit((1920, 1080), (1280, 1000)), (0, 140, 1280, 720));
    assert_eq!(fit((1920, 1080), (2000, 720)), (360, 0, 1280, 720));
    assert_eq!(fit((320, 180), (0, 0)), (0, 0, 0, 0));
}

#[test]
fn display_formats_and_row_padding() {
    assert_eq!(
        DisplayFormat::from_word(0x8000_0000).expect("bgra"),
        DisplayFormat::Bgra8Srgb
    );
    assert_eq!(
        DisplayFormat::from_word(0x8000_2200).expect("rgba"),
        DisplayFormat::Rgba8Srgb
    );
    let refusal = DisplayFormat::from_word(0x8806_0000).expect_err("10-bit");
    assert!(refusal.to_string().contains("0x88060000"), "{refusal}");
    let shape = SurfaceShape {
        format: DisplayFormat::Bgra8Srgb,
        width: 2,
        height: 2,
        pitch: 3,
    };
    assert_eq!(shape.byte_count().expect("bytes"), 24);
    // two rows of three texels; the third of each row is padding
    let bytes = [
        [1, 2, 3, 4, 5, 6, 7, 8, 99, 99, 99, 99],
        [9, 10, 11, 12, 13, 14, 15, 16, 99, 99, 99, 99],
    ]
    .concat();
    assert_eq!(
        shape.to_rgba(&bytes),
        [3, 2, 1, 4, 7, 6, 5, 8, 11, 10, 9, 12, 15, 14, 13, 16]
    );
    assert_eq!(
        shape.to_bgra(&bytes),
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    );
    let narrow = SurfaceShape { pitch: 1, ..shape };
    assert!(narrow.byte_count().is_err(), "a pitch below the width");
    let empty = SurfaceShape { height: 0, ..shape };
    assert!(empty.byte_count().is_err());
}

/// A tiled display buffer nothing rendered into can be shown without a detiler only when its
/// whole extent (rows rounded up to 64) holds one texel value.
#[test]
fn a_tiled_surface_of_one_value_needs_no_detiler() {
    let shape = SurfaceShape {
        format: DisplayFormat::Bgra8Srgb,
        width: 1920,
        height: 1080,
        pitch: 1920,
    };
    assert_eq!(shape.tiled_byte_count().expect("bytes"), 1920 * 1088 * 4);
    let black = [0u8, 0, 0, 255].repeat(6);
    assert_eq!(single_texel(&black), Some([0, 0, 0, 255]));
    let mut one_off = black.clone();
    one_off[21] = 1;
    assert_eq!(single_texel(&one_off), None);
    assert_eq!(single_texel(&black[..22]), None, "a partial texel");
    assert_eq!(single_texel(&[]), None);
}
