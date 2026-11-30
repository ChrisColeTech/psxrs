//! Known-plaintext round-trips through the real Kraken decode paths (docs/06 §1): the
//! `pkg5_support` encoders construct tANS, RLE and recursive entropy payloads from the
//! plaintext itself, and the real block decoder must return that plaintext byte-for-byte. The
//! census must count every kind the fixtures exercise; no cross-implementation reference for
//! tANS/RLE exists (KRAKEN.md's reference boundary), so the oracle is byte equality.

use package::constants::kraken;
use package::formats::kraken::census::{EntropyCensus, inspect_block};
use package::formats::kraken::decode_block;

mod pkg5_support;
use pkg5_support::framing::{framed, framed_short_output};
use pkg5_support::{rle_encode, tans_encode};

fn decode_payload(
    payload: &[u8],
    size: usize,
) -> Result<Vec<u8>, package::formats::kraken::Status> {
    let mut dst = vec![0u8; size];
    decode_block(payload, 0, 0, &mut dst)?;
    Ok(dst)
}

fn inspect(
    payload: &[u8],
    output: usize,
) -> Result<EntropyCensus, package::formats::kraken::Status> {
    inspect_block(payload, 0, 0, output)
}

#[test]
fn tans_payloads_round_trip_known_plaintext() {
    let cases: [&[u8]; 4] = [
        b"ababababababababababababababab\x03\x0a\x11\x18\x1f",
        b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\x03\x0a\x11\x18\x1f",
        b"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\x03\x0a\x11\x18\x1f",
        b"ababababababababababab\x03\x0a\x11\x18\x1f",
    ];
    for plaintext in cases {
        let body = tans_encode::tans_two_symbol(plaintext);
        let payload = framed_short_output(kraken::ENTROPY_TANS as u8, &body, plaintext.len());
        assert_eq!(
            decode_payload(&payload, plaintext.len()).expect("decodes"),
            plaintext
        );
    }
}

#[test]
fn rle_payloads_round_trip_runs_and_literals() {
    let mut runs = Vec::new();
    for count in [1usize, 2, 3, 63, 64, 127, 128, 129, 255, 4096] {
        runs.extend(vec![0xA5u8; count]);
        runs.push(0x5A);
    }
    for body in [rle_encode::shared(&runs), rle_encode::nested(&runs)] {
        let payload = framed(kraken::ENTROPY_RLE, &body, runs.len());
        assert_eq!(decode_payload(&payload, runs.len()).expect("decodes"), runs);
    }
    // The one-byte body still fills any exact output.
    let payload = framed(kraken::ENTROPY_RLE, &[0x77], 300);
    assert_eq!(
        decode_payload(&payload, 300).expect("decodes"),
        vec![0x77; 300]
    );
}

#[test]
fn recursive_payloads_concatenate_children_of_every_kind() {
    let first = vec![0x11u8; 70];
    let mut second = Vec::new();
    second.extend(b"ab".repeat(20));
    second.extend([3u8, 10, 17, 24, 31]);
    let third = vec![0x22u8; 30];
    let mut body = vec![3u8];
    body.extend(framed(
        kraken::ENTROPY_RLE,
        &rle_encode::shared(&first),
        first.len(),
    ));
    body.extend(framed_short_output(
        kraken::ENTROPY_TANS as u8,
        &tans_encode::tans_two_symbol(&second),
        second.len(),
    ));
    body.extend(framed(
        kraken::ENTROPY_RLE,
        &rle_encode::nested(&third),
        third.len(),
    ));
    let total = first.len() + second.len() + third.len();
    let payload = framed(kraken::ENTROPY_RECURSIVE, &body, total);
    let decoded = decode_payload(&payload, total).expect("decodes");
    assert_eq!(&decoded[..first.len()], &first[..]);
    assert_eq!(
        &decoded[first.len()..first.len() + second.len()],
        &second[..]
    );
    assert_eq!(&decoded[first.len() + second.len()..], &third[..]);
}

#[test]
fn the_fixtures_exercise_every_entropy_kind_for_the_census() {
    let plaintext = b"abababababab\x03\x0a\x11\x18\x1f";
    let runs: Vec<u8> = vec![0xA5; 200];
    let mut body = vec![2u8];
    body.extend(framed(
        kraken::ENTROPY_RLE,
        &rle_encode::shared(&runs),
        runs.len(),
    ));
    body.extend(framed_short_output(
        kraken::ENTROPY_TANS as u8,
        &tans_encode::tans_two_symbol(plaintext),
        plaintext.len(),
    ));
    let total = runs.len() + plaintext.len();
    let payloads = [
        (
            framed_short_output(
                kraken::ENTROPY_TANS as u8,
                &tans_encode::tans_two_symbol(plaintext),
                plaintext.len(),
            ),
            plaintext.len(),
        ),
        (
            framed(kraken::ENTROPY_RLE, &rle_encode::shared(&runs), runs.len()),
            runs.len(),
        ),
        (framed(kraken::ENTROPY_RECURSIVE, &body, total), total),
    ];
    let mut counted = [0u64; 8];
    for (payload, output) in payloads {
        let found = inspect(&payload, output).expect("the census frames the payload");
        for (slot, count) in counted.iter_mut().zip(found.arrays) {
            *slot += count;
        }
    }
    assert_eq!(counted[kraken::ENTROPY_TANS as usize], 2);
    assert_eq!(counted[kraken::ENTROPY_RLE as usize], 2);
    assert_eq!(counted[kraken::ENTROPY_RECURSIVE as usize], 1);
    assert_eq!(counted[kraken::ENTROPY_RAW as usize], 0);
}
