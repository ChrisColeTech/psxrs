//! Entropy census framing tests. Unsupported codecs are counted without being decoded.

use psxrs_package::constants::kraken;
use psxrs_package::formats::kraken::census::inspect_block;

fn short_array(codec: u8, body: &[u8], output_extra: usize) -> Vec<u8> {
    let src = body.len();
    let bits = ((0x80 | (usize::from(codec) << 4)) << 16) | (output_extra << 10) | src;
    let mut out = vec![(bits >> 16) as u8, (bits >> 8) as u8, bits as u8];
    out.extend_from_slice(body);
    out
}

#[test]
fn unsupported_entropy_types_are_counted_before_decode() {
    for codec in [1u8, 3, 6, 7] {
        let payload = short_array(codec, &[0], 1);
        let found = inspect_block(&payload, 0, 0, 2).expect("framing is valid");
        assert_eq!(found.arrays[codec as usize], 1);
        assert_eq!(found.total(), 1);
    }
}

#[test]
fn recursive_arrays_count_their_children() {
    let mut body = vec![2];
    body.extend_from_slice(&[0x80, 1, 9]);
    body.extend_from_slice(&[0x80, 2, 8, 7]);
    let payload = short_array(kraken::ENTROPY_RECURSIVE as u8, &body, 2);
    let found = inspect_block(&payload, 0, 0, payload.len() + 1).expect("recursive framing");
    assert_eq!(found.arrays[kraken::ENTROPY_RECURSIVE as usize], 1);
    assert_eq!(found.arrays[kraken::ENTROPY_RAW as usize], 2);
}

#[test]
fn malformed_or_trailing_arrays_are_rejected() {
    assert!(inspect_block(&[0x90, 4], 0, 0, 3).is_err());
    let mut payload = short_array(1, &[0], 1);
    payload.push(0);
    assert!(inspect_block(&payload, 0, 0, 2).is_err());
}

#[test]
fn stored_chunks_have_no_entropy_arrays() {
    let found = inspect_block(&[1, 2, 3], 0, 0, 3).expect("stored");
    assert_eq!(found.total(), 0);
}
