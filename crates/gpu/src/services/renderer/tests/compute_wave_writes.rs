use super::covered;

#[test]
fn a_strided_buffer_covers_stride_times_records_past_the_largest_offset() {
    let words = [0x1000, 0x0010_0002, 64, 0];
    assert_eq!(covered(words, 8), (0x2_0000_1000, 8 + 16 * 64));
}

/// First Light's V#s carry 0x70 in word 1's bits 8-15 (the check run, docs/waves/W3.md §7):
/// the address is 40 bits, as the wave model reads it.
#[test]
fn the_base_is_forty_bits_as_the_wave_model_reads_it() {
    let words = [0x6830_b1ec, 0x0000_7008, 0x251a0, 0];
    assert_eq!(covered(words, 0), (0x8_6830_b1ec, 0x251a0));
}

#[test]
fn an_unstrided_buffer_covers_its_records_as_bytes() {
    let words = [0x8000, 0, 256, 0];
    assert_eq!(covered(words, 0), (0x8000, 256));
}
