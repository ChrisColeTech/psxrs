use super::{colour, colour_16_16, colour_32_32};

/// A 32_32 float target's register clear texel is two floats; the fixed codes are 0 and 1.
#[test]
fn a_32_32_float_clear_reads_two_words() {
    let words = [(-2.5f32).to_bits(), 8.0f32.to_bits()];
    assert_eq!(colour_32_32(0x20, words), Some([-2.5, 8.0, 0.0, 1.0]));
    assert_eq!(colour_32_32(0x00, words), Some([0.0; 4]));
    assert_eq!(colour_32_32(0xc0, words), Some([1.0; 4]));
    assert_eq!(colour_32_32(0x10, words), None);
}

/// A 16_16 float target's register clear texel is two halves; the fixed codes are as 8_8_8_8's.
#[test]
fn a_16_16_float_clear_reads_two_halves() {
    // 1.0 (0x3c00), and -2.5 (0xc100).
    let texel = [0x00, 0x3c, 0x00, 0xc1];
    assert_eq!(colour_16_16(0x20, texel), Some([1.0, -2.5, 0.0, 1.0]));
    assert_eq!(colour_16_16(0x00, texel), Some([0.0; 4]));
    assert_eq!(colour_16_16(0x80, texel), Some([1.0, 1.0, 1.0, 0.0]));
    assert_eq!(colour_16_16(0x01, texel), None);
    // The smallest subnormal half, and an infinity.
    assert_eq!(
        colour_16_16(0x20, [1, 0, 0, 0x7c]).map(|it| it[1]),
        Some(f32::INFINITY)
    );
    assert_eq!(
        colour_16_16(0x20, [1, 0, 0, 0]).map(|it| it[0]),
        Some(2f32.powi(-24))
    );
}

/// Each clear code's colour (red, green, blue, alpha), as rps5e decodes them for 8_8_8_8.
#[test]
fn each_clear_code_has_its_colour() {
    let texel = [0x10, 0x20, 0x30, 0xff];
    let unit = |byte: u8| f32::from(byte) / 255.0;
    assert_eq!(colour(0x00, texel, 0), Some([0.0; 4]));
    let red_first = [unit(0x10), unit(0x20), unit(0x30), 1.0];
    assert_eq!(colour(0x20, texel, 0), Some(red_first));
    let blue_first = [unit(0x30), unit(0x20), unit(0x10), 1.0];
    assert_eq!(colour(0x20, texel, 1), Some(blue_first));
    assert_eq!(colour(0x40, texel, 0), Some([0.0, 0.0, 0.0, 1.0]));
    assert_eq!(colour(0x80, texel, 1), Some([1.0, 1.0, 1.0, 0.0]));
    assert_eq!(colour(0xc0, texel, 0), Some([1.0; 4]));
    for other in [0x01, 0x60, 0xff] {
        assert_eq!(colour(other, texel, 0), None, "{other:#x}");
    }
}
