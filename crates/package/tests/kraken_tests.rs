//! Kraken round-trips on synthetic fixtures (docs/00 §5): stored blocks, the raw (memcpy)
//! entropy path, the generated Golomb-Rice table's format facts, and the one-/two-chunk
//! framing. tANS, RLE and recursive entropy carry hardcoded known-answer vectors here
//! (docs/06 §1) alongside the pkg5_support encoder round-trips (kraken_fixture_tests); the
//! Huffman entropy path itself is proven against the owner's real dump (dump_ps5_tests),
//! whose blocks were produced by the console's own encoder — the only faithful fixture for it.

use package::constants::kraken;
use package::formats::kraken::{Status, decode_block, rice, tans};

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
fn tans_sparse_table_known_answers() {
    // L=256; 'a' and 'b' each have weight 128. Five output bytes are the final states.
    let table = [0x01, 0x0C, 0x30, 0x0C, 0x40];
    let mut body = table.to_vec();
    body.extend([10, 30, 50, 40, 20]);
    let mut output = [0u8; 5];
    tans::decode(&body, &mut output).expect("states");
    assert_eq!(output, [10, 20, 30, 40, 50]);

    let mut round = table.to_vec();
    round.extend([10, 30, 50, 0x01, 40, 20]);
    let mut output = [0u8; 6];
    tans::decode(&round, &mut output).expect("one tANS round");
    assert_eq!(output, [b'a', 21, 20, 30, 40, 50]);
    round.push(99);
    assert_eq!(tans::decode(&round, &mut output), Err(Status::Malformed));
}

#[test]
fn tans_eight_symbols_and_states_known_answer() {
    // A frozen known answer for the sparse two-symbol table: eight 'a' symbols, then the five
    // final states 3, 10, 17, 24, 31, decoded through the 3-byte short header form.
    let payload: [u8; 15] = [
        0x90, 0x00, 0x0C, 0x01, 0x0C, 0x30, 0x0C, 0x40, 0x00, 0x04, 0x0F, 0x13, 0x05, 0x0C, 0x02,
    ];
    let mut dst = vec![0u8; 13];
    decode_block(&payload, 0, 0, &mut dst).expect("the known answer decodes");
    assert_eq!(dst, b"aaaaaaaa\x03\x0a\x11\x18\x1f");
}

fn coded(codec: u8, body: &[u8], output: usize) -> Vec<u8> {
    let size = output - 1;
    let bits = ((size & 0x3FFF) << 18) | body.len();
    let mut framed = vec![(codec << 4) | (size >> 14) as u8];
    framed.extend_from_slice(&(bits as u32).to_be_bytes());
    framed.extend_from_slice(body);
    framed
}

#[test]
fn rle_one_byte_body_fills_exact_output() {
    let payload = coded(kraken::ENTROPY_RLE as u8, &[0xA5], 32);
    let mut dst = vec![0u8; 32];
    decode_block(&payload, 0, 0, &mut dst).expect("RLE");
    assert_eq!(dst, vec![0xA5; 32]);
    assert_eq!(
        decode_block(&payload[..payload.len() - 1], 0, 0, &mut dst),
        Err(Status::Malformed)
    );
}

#[test]
fn rle_shared_commands_run_two_fills_known_answer() {
    // A frozen known answer: the shared form (body[0] == 0) with two fill commands decodes to
    // three 0x11 bytes then forty 0x22 bytes through the 3-byte short header form.
    let payload: [u8; 12] = [
        0xB0, 0x84, 0x09, 0x00, 0x11, 0x22, 0x00, 0x1A, 0x01, 0xC0, 0x10, 0x01,
    ];
    let mut dst = vec![0u8; 43];
    decode_block(&payload, 0, 0, &mut dst).expect("the known answer decodes");
    assert_eq!(&dst[..3], &[0x11; 3]);
    assert_eq!(&dst[3..], &[0x22; 40]);
}

#[test]
fn recursive_arrays_concatenate_nested_outputs() {
    let left = coded(kraken::ENTROPY_RLE as u8, &[0x11], 10);
    let right = coded(kraken::ENTROPY_RLE as u8, &[0x22], 10);
    let mut body = vec![2];
    body.extend(left);
    body.extend(right);
    let payload = coded(kraken::ENTROPY_RECURSIVE as u8, &body, 20);
    let mut dst = vec![0u8; 20];
    decode_block(&payload, 0, 0, &mut dst).expect("recursive");
    assert_eq!(&dst[..10], &[0x11; 10]);
    assert_eq!(&dst[10..], &[0x22; 10]);

    let mut plain = vec![0x80];
    plain.extend(coded(kraken::ENTROPY_RLE as u8, &[0x33], 20));
    let payload = coded(kraken::ENTROPY_RECURSIVE as u8, &plain, 20);
    decode_block(&payload, 0, 0, &mut dst).expect("plain multi-array recursive");
    assert_eq!(dst, vec![0x33; 20]);
}

#[test]
fn recursive_raw_and_rle_children_known_answer() {
    // A frozen known answer: a recursive body whose children are one raw array and one
    // one-byte RLE fill, through the 3-byte short header form.
    let payload: [u8; 12] = [
        0xD0, 0x30, 0x09, 0x02, 0x80, 0x02, 0x11, 0x22, 0xB0, 0x48, 0x01, 0x77,
    ];
    let mut dst = vec![0u8; 22];
    decode_block(&payload, 0, 0, &mut dst).expect("the known answer decodes");
    assert_eq!(&dst[..2], &[0x11, 0x22]);
    assert_eq!(&dst[2..], &[0x77; 20]);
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
