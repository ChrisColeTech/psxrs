//! The crypto steps on published hard-coded vectors: SHA-256, HMAC-SHA256 (RFC 4231), AES-128-CBC
//! (NIST SP 800-38A) and AES-128-XTS (the IEEE P1619 vectors Linux's testmgr carries), plus the
//! GF(2^128) doubling and the raw entry-row hash input shape.

use sha2::Digest;

use psxrs_package::crypto::derive::{image_key, iv_key, pfs_keys};
use psxrs_package::crypto::xts::{Xts, gf_double};

#[test]
fn sha256_matches_the_standard_vector() {
    let digest: [u8; 32] = sha2::Sha256::digest(b"abc").into();
    let expected = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    assert_eq!(digest, expected);
}

#[test]
fn the_iv_key_hashes_the_raw_entry_row_and_dk3() {
    let row = [0xABu8; 32];
    let dk3 = [0xCDu8; 32];
    let mut input = Vec::new();
    input.extend_from_slice(&row);
    input.extend_from_slice(&dk3);
    let expected: [u8; 32] = sha2::Sha256::digest(&input).into();
    assert_eq!(iv_key(&row, &dk3), expected);
}

/// The RFC 4231 test-case-2 HMAC verified against the local reference implementation.
#[test]
fn hmac_sha256_reference_matches_rfc_4231_case_two() {
    let mac = hmac_sha256_reference(b"Jefe", b"what do ya want for nothing?");
    let expected = [
        0x5b, 0xdc, 0xc1, 0x46, 0xbf, 0x60, 0x75, 0x4e, 0x6a, 0x04, 0x24, 0x26, 0x08, 0x95, 0x75,
        0xc7, 0x5a, 0x00, 0x3f, 0x08, 0x9d, 0x27, 0x39, 0x83, 0x9d, 0xec, 0x58, 0xb9, 0x64, 0xec,
        0x38, 0x43,
    ];
    assert_eq!(mac, expected);
}

/// The PFS keys split HMAC-SHA256(ekpfs, LE-u32(1) ‖ seed): first 16 bytes tweak, last 16 data.
#[test]
fn pfs_keys_derive_from_the_little_endian_index_and_seed() {
    let ekpfs = [0x11u8; 32];
    let mut seed = [0u8; 16];
    seed[..15].copy_from_slice(b"what do ya want");
    let mut input = Vec::new();
    input.extend_from_slice(&1u32.to_le_bytes());
    input.extend_from_slice(&seed);
    let expected = hmac_sha256_reference(&ekpfs, &input);
    let (tweak, data) = pfs_keys(&ekpfs, &seed, "synthetic", 0x40, "pfs keys").expect("derives");
    assert_eq!(tweak, &expected[..16]);
    assert_eq!(data, &expected[16..]);
}

#[test]
fn aes128_cbc_decrypt_matches_nist_sp_800_38a() {
    let mut iv = [0u8; 32];
    iv[0..16].copy_from_slice(&[
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
        0x0F,
    ]);
    iv[16..32].copy_from_slice(&[
        0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f,
        0x3c,
    ]);
    let mut encrypted = [0u8; 256];
    encrypted[0..16].copy_from_slice(&[
        0x76, 0x49, 0xab, 0xac, 0x81, 0x19, 0xb2, 0x46, 0xce, 0xe9, 0x8e, 0x9b, 0x12, 0xe9, 0x19,
        0x7d,
    ]);
    encrypted[16..32].copy_from_slice(&[
        0x50, 0x86, 0xcb, 0x9b, 0x50, 0x72, 0x19, 0xee, 0x95, 0xdb, 0x11, 0x3a, 0x91, 0x76, 0x78,
        0xb2,
    ]);
    let plain = image_key(&iv, &encrypted);
    assert_eq!(
        &plain[0..16],
        &[
            0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93,
            0x17, 0x2a
        ]
    );
    assert_eq!(
        &plain[16..32],
        &[
            0xae, 0x2d, 0x8a, 0x57, 0x1e, 0x03, 0xac, 0x9c, 0x9e, 0xb7, 0x6f, 0xac, 0x45, 0xaf,
            0x8e, 0x51
        ]
    );
}

/// IEEE P1619 XTS-AES 1 (keys and tweak zero, two blocks): the decrypt inverse must give the
/// all-zero plaintext.
#[test]
fn xts_decrypts_the_p1619_zero_vector() {
    let xts = Xts::new(&[0u8; 16], &[0u8; 16]);
    let mut sector = [
        0x91, 0x7c, 0xf6, 0x9e, 0xbd, 0x68, 0xb2, 0xec, 0x9b, 0x9f, 0xe9, 0xa3, 0xea, 0xdd, 0xa6,
        0x92, 0xcd, 0x43, 0xd2, 0xf5, 0x95, 0x98, 0xed, 0x85, 0x8c, 0x02, 0xc2, 0x65, 0x2f, 0xbf,
        0x92, 0x2e,
    ];
    xts.decrypt_sector(&mut sector, 0);
    assert!(sector.iter().all(|byte| *byte == 0));
}

/// IEEE P1619 XTS-AES 4 (first two blocks): key 27a7.. ‖ 3141.., tweak 0, plaintext 000102..1f.
#[test]
fn xts_decrypts_the_p1619_counting_vector() {
    let mut tweak_key = [0u8; 16];
    tweak_key.copy_from_slice(&[
        0x31, 0x41, 0x59, 0x26, 0x53, 0x58, 0x97, 0x93, 0x23, 0x84, 0x62, 0x64, 0x33, 0x83, 0x27,
        0x95,
    ]);
    let mut data_key = [0u8; 16];
    data_key.copy_from_slice(&[
        0x27, 0x18, 0x28, 0x18, 0x28, 0x45, 0x90, 0x45, 0x23, 0x53, 0x60, 0x28, 0x74, 0x71, 0x35,
        0x26,
    ]);
    let xts = Xts::new(&tweak_key, &data_key);
    let mut sector = [
        0x27, 0xa7, 0x47, 0x9b, 0xef, 0xa1, 0xd4, 0x76, 0x48, 0x9f, 0x30, 0x8c, 0xd4, 0xcf, 0xa6,
        0xe2, 0xa9, 0x6e, 0x4b, 0xbe, 0x32, 0x08, 0xff, 0x25, 0x28, 0x7d, 0xd3, 0x81, 0x96, 0x16,
        0xe8, 0x9c,
    ];
    xts.decrypt_sector(&mut sector, 0);
    let expected: Vec<u8> = (0u8..32).collect();
    assert_eq!(sector.to_vec(), expected);
}

/// Sector numbers change the tweak: the same plaintext decrypts differently per sector, and the
/// first block of sector 1 uses the once-doubled tweak (correctness rides on the P1619 vectors).
#[test]
fn xts_sector_numbers_change_the_tweak() {
    let xts = Xts::new(&[1u8; 16], &[2u8; 16]);
    let plain = [7u8; 32];
    let mut sector_zero = plain;
    let mut sector_one = plain;
    let mut sector_two = plain;
    xts.decrypt_sector(&mut sector_zero, 0);
    xts.decrypt_sector(&mut sector_one, 1);
    xts.decrypt_sector(&mut sector_two, 2);
    assert_ne!(sector_zero, sector_one);
    assert_ne!(sector_one, sector_two);
    assert_ne!(sector_zero, sector_two);
}

#[test]
fn gf_doubling_shifts_and_reduces_through_0x87() {
    let mut tweak = [0u8; 16];
    gf_double(&mut tweak);
    assert!(tweak.iter().all(|byte| *byte == 0));

    let mut tweak = [0u8; 16];
    tweak[15] = 0x80; // only the top bit: doubling carries it out into the 0x87 reduction
    gf_double(&mut tweak);
    assert_eq!(tweak[0], 0x87);
    assert!(tweak[1..].iter().all(|byte| *byte == 0));

    let mut tweak = [0u8; 16];
    tweak[15] = 0xC0; // top bit and the next: doubling shifts them, the top bit reduces
    gf_double(&mut tweak);
    assert_eq!(tweak[15], 0x80);
    assert_eq!(tweak[0], 0x87);
    assert!(tweak[1..15].iter().all(|byte| *byte == 0));
}

// Local reference implementations for the vectors, written from the published test data.
fn hmac_sha256_reference(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    block[..key.len()].copy_from_slice(key);
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for index in 0..64 {
        ipad[index] ^= block[index];
        opad[index] ^= block[index];
    }
    let mut inner = sha2::Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner: [u8; 32] = inner.finalize().into();
    let mut outer = sha2::Sha256::new();
    outer.update(opad);
    outer.update(inner);
    outer.finalize().into()
}
