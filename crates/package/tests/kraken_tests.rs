//! Kraken round-trips on synthetic fixtures (docs/00 §5): stored blocks, the raw (memcpy)
//! entropy path, the generated Golomb-Rice table's format facts, and the one-/two-chunk
//! framing. The unsupported entropy codecs are refused by name, never guessed. The Huffman
//! entropy path itself is proven against the owner's real dump (dump_ps5_tests), whose blocks
//! were produced by the console's own encoder — the only faithful fixture for it.

use psxrs_package::constants::kraken;
use psxrs_package::formats::kraken::{Status, decode_block, rice};

#[test]
fn a_stored_block_copies() {
    let src: Vec<u8> = (0..64u8).collect();
    let mut dst = vec![0u8; 64];
    decode_block(&src, kraken::CHUNK0_NEW_LZ, 64, &mut dst).expect("stored");
    assert_eq!(src, dst);
}

#[test]
fn an_empty_block_round_trips_only_when_empty() {
    let mut dst = [];
    assert!(decode_block(&[], kraken::CHUNK0_NEW_LZ, 0, &mut dst).is_ok());
    assert_eq!(
        decode_block(&[1], kraken::CHUNK0_NEW_LZ, 0, &mut dst),
        Err(Status::Malformed)
    );
}

#[test]
fn raw_entropy_arrays_expand_through_the_header() {
    let mut dst = vec![0u8; 8];
    // One chunk, raw entropy path: flags without CHUNK0_NEW_LZ, payload = entropy array.
    let mut payload = vec![0x80u8, 0x08]; // 2-byte raw header: size 8
    payload.extend_from_slice(&[1u8, 2, 3, 4, 5, 6, 7, 8]);
    decode_block(&payload, 0, 0, &mut dst).expect("raw");
    assert_eq!(dst, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(
        decode_block(&[0x81, 0x00], 0, 0, &mut dst),
        Err(Status::Malformed)
    );
}

#[test]
fn the_generated_rice_table_holds_its_format_facts() {
    let table = rice::rice_val();
    // Single set bits: nibble = the leading-zero count, carry = the trailing-zero count.
    assert_eq!(table[0x01], 0x0000_0007);
    assert_eq!(table[0x40], 0x6000_0001);
    assert_eq!(table[0x80], 0x7000_0000);
    // Gaps between set bits; the trailing-zero carry.
    assert_eq!(table[0x05], 0x0000_0105);
    assert_eq!(table[0x0D], 0x0001_0004);
    assert_eq!(table[0xFF], 0);
    for v in 0..256 {
        assert_eq!(rice::rice_len(v), (v as u32).count_ones() as u8);
    }
}

#[test]
fn tans_rle_and_recursive_entropy_are_refused_by_name() {
    for (codec, header) in [
        (kraken::ENTROPY_TANS, [0x90u8, 0x04, 0x02, 0, 0]),
        (kraken::ENTROPY_RLE, [0xB0u8, 0x04, 0x02, 0, 0]),
        (kraken::ENTROPY_RECURSIVE, [0xD0u8, 0x04, 0x02, 0, 0]),
    ] {
        let mut dst = vec![0u8; 16];
        let status = decode_block(&header, 0, 0, &mut dst).expect_err("refused");
        assert_eq!(status, Status::UnsupportedEntropy(codec), "codec {codec}");
    }
}

#[test]
fn a_two_chunk_block_decodes_both_halves() {
    // Two stored 128 KiB halves framed by the first chunk's compressed length; the two-chunk
    // path only engages past the 128 KiB chunk maximum.
    let half: Vec<u8> = (0..=255u8).cycle().take(kraken::CHUNK_MAX).collect();
    let mut payload = half.clone();
    payload.extend(half.iter().map(|b| b.wrapping_add(1)));
    let mut dst = vec![0u8; 2 * kraken::CHUNK_MAX];
    decode_block(&payload, 0, kraken::CHUNK_MAX as u32, &mut dst).expect("two chunks");
    assert_eq!(dst[..kraken::CHUNK_MAX], half);
    assert_eq!(
        dst[kraken::CHUNK_MAX..],
        half.iter().map(|b| b.wrapping_add(1)).collect::<Vec<u8>>()
    );
}
