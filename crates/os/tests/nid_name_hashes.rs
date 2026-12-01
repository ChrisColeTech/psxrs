//! Every row of the PS5 name table is checked against the NID scheme itself: a NID is the first
//! eight bytes of SHA-1(name + a fixed 16-byte suffix), read little-endian and written as
//! big-endian base64 with `+` and `-`, without its padding.

const SUFFIX: [u8; 16] = [
    0x51, 0x8d, 0x64, 0xa6, 0x35, 0xde, 0xd8, 0xc1, 0xe6, 0xb0, 0x39, 0xb1, 0xc3, 0xe5, 0x52, 0x30,
];
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-";

fn sha1(message: &[u8]) -> [u8; 20] {
    let mut state = [
        0x6745_2301u32,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];
    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&(message.len() as u64 * 8).to_be_bytes());
    for block in padded.chunks(64) {
        let mut w = [0u32; 80];
        for (index, word) in block.chunks(4).enumerate() {
            w[index] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for index in 16..80 {
            w[index] = (w[index - 3] ^ w[index - 8] ^ w[index - 14] ^ w[index - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (index, word) in w.iter().enumerate() {
            let (f, k) = match index / 20 {
                0 => ((b & c) | (!b & d), 0x5a82_7999),
                1 => (b ^ c ^ d, 0x6ed9_eba1),
                2 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
        }
        for (slot, value) in state.iter_mut().zip([a, b, c, d, e]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut digest = [0u8; 20];
    for (index, word) in state.iter().enumerate() {
        digest[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

fn nid(name: &str) -> String {
    let mut message = name.as_bytes().to_vec();
    message.extend_from_slice(&SUFFIX);
    let digest = sha1(&message);
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);
    let value = u64::from_le_bytes(first);
    // 64 bits as eleven 6-bit digits, the last one carrying four bits.
    (0..11)
        .map(|digit| {
            let shift = 58 - digit * 6;
            let index = if shift >= 0 {
                (value >> shift) & 63
            } else {
                (value << -shift) & 63
            };
            ALPHABET[index as usize] as char
        })
        .collect()
}

#[test]
fn sha1_matches_the_standard_vector() {
    let digest = sha1(b"abc");
    assert_eq!(digest[..4], [0xa9, 0x99, 0x3e, 0x36]);
    assert_eq!(digest[16..], [0x9c, 0xd0, 0xd8, 0x9d]);
}

#[test]
fn the_scheme_reproduces_a_known_ps4_nid() {
    assert_eq!(nid("sceKernelIsNeoMode"), "WslcK1FQcGI");
    assert_eq!(nid("sceVideoOutOpen"), "Up36PTk687E");
}

#[test]
fn every_ps5_row_name_hashes_to_its_nid() {
    let rows: Vec<_> = os::ps5_rows().collect();
    assert!(rows.len() >= 516);
    for (library, row_nid, name) in &rows {
        assert_eq!(&nid(name), row_nid, "{library}:{name}");
    }
    let mut keys: Vec<_> = rows
        .iter()
        .map(|(library, nid, _)| (*library, *nid))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), rows.len());
}

#[test]
fn a_name_is_found_on_either_console() {
    assert_eq!(
        os::nid_name("libSceVideoOut", "Up36PTk687E"),
        Some("sceVideoOutOpen")
    );
    assert_eq!(
        os::nid_name("libkernel", "yu17wG8L5FI"),
        Some("sceKernelHasTrinityMode")
    );
    assert_eq!(os::nid_name("libkernel", "no-such-nid"), None);
}
