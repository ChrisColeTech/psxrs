#![allow(clippy::expect_used)]

use super::integers;
use crate::model::descriptors::BufferView;

fn view(data_format: u32, number_format: u32) -> BufferView {
    BufferView {
        address: 0,
        stride: 0,
        records: 0,
        data_format,
        number_format,
    }
}

fn words(view: &BufferView, bytes: &[u8], stride: u32, offset: u32) -> Vec<u32> {
    let found = integers(view).expect("an integer format");
    let found = found.words(bytes, stride, offset);
    let words = found.as_chunks::<4>().0.iter();
    words.map(|word| u32::from_le_bytes(*word)).collect()
}

/// Each element is taken from its place in the record, widened by its sign, and filled up
/// with 0, 0 and 1.
#[test]
fn integer_attributes_become_words() {
    let bytes = [9, 9, 1, 2, 254, 255, 9, 9, 5, 6, 7, 128];
    let unsigned = words(&view(10, 4), &bytes, 6, 2);
    assert_eq!(unsigned, [1, 2, 254, 255, 5, 6, 7, 128]);
    let signed = words(&view(10, 5), &bytes, 6, 2);
    let negative = |value: i32| value.cast_unsigned();
    assert_eq!(signed[..4], [1, 2, negative(-2), negative(-1)]);
    assert_eq!(signed[4..], [5, 6, 7, negative(-128)]);
    let pair = words(&view(5, 5), &[0xfe, 0xff, 3, 0], 4, 0);
    assert_eq!(pair, [negative(-2), 3, 0, 1]);
    let wide = words(&view(4, 4), &[1, 2, 3, 0x84], 4, 0);
    assert_eq!(wide, [0x8403_0201, 0, 0, 1]);
}

/// Without a stride there is one element; one that runs past the buffer reads zero there.
#[test]
fn one_element_and_a_short_one() {
    assert_eq!(words(&view(3, 4), &[7, 8, 1, 1], 0, 0), [7, 8, 0, 1]);
    assert_eq!(
        words(&view(10, 4), &[1, 2, 3, 4, 5], 4, 0),
        [1, 2, 3, 4, 5, 0, 0, 0]
    );
}

/// Floats, normalized and scaled numbers keep their own path, and so do packed formats.
#[test]
fn other_formats_are_not_integers() {
    for number in [0, 1, 2, 3, 7] {
        assert!(integers(&view(10, number)).is_none(), "{number}");
    }
    assert!(integers(&view(9, 4)).is_none(), "10-10-10-2");
    assert!(integers(&view(14, 6)).is_none(), "32-bit SnormNz");
}

/// SnormNz channels are `(2s + 1) / (2^n - 1)`, never 0; a missing one is 0, 0 and 1.0.
#[test]
fn snorm_nz_channels_become_floats() {
    let float = |words: Vec<u32>| words.into_iter().map(f32::from_bits).collect::<Vec<_>>();
    let wide = float(words(
        &view(12, 6),
        &[0, 0, 0xff, 0x7f, 0, 0x80, 0xff, 0xff],
        8,
        0,
    ));
    let most = 65535.0;
    assert_eq!(wide, [1.0 / most, 1.0, -1.0, -1.0 / most]);
    let pair = float(words(&view(3, 6), &[0x7f, 0x80], 2, 0));
    assert_eq!(pair, [1.0, -1.0, 0.0, 1.0]);
}
