use super::colour;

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
