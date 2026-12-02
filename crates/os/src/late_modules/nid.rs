//! A symbol name's NID, as the consoles' modules name their symbols: the first 8 bytes of the
//! SHA-1 of the name and a fixed suffix, last byte first, in base 64 without padding and with `-`
//! for `/`. reference-matched: shadPS4Plus `core/module.cpp:60-82`, PS4Recomp
//! `libkernel/ps4_sysmodule.c:57-94`.

use sha1::{Digest, Sha1};

const SUFFIX: [u8; 16] = [
    0x51, 0x8d, 0x64, 0xa6, 0x35, 0xde, 0xd8, 0xc1, 0xe6, 0xb0, 0x39, 0xb1, 0xc3, 0xe5, 0x52, 0x30,
];
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-";
/// 64 bits are ten digits of six bits, and one of four.
const WHOLE_DIGITS: u32 = 10;

pub(super) fn of(name: &str) -> String {
    let hash = Sha1::new()
        .chain_update(name.as_bytes())
        .chain_update(SUFFIX)
        .finalize();
    let first = hash.iter().take(8).rev();
    let value = first.fold(0u64, |value, byte| value << 8 | u64::from(*byte));
    let digit = |bits: u64| char::from(DIGITS[(bits & 0x3f) as usize]);
    (0..WHOLE_DIGITS)
        .map(|index| digit(value >> (58 - 6 * index)))
        .chain([digit(value << 2)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::of;

    #[test]
    fn names_have_the_nids_of_the_tables() {
        for (nid, name) in [
            ("BaOKcng8g88", "module_start"),
            ("KpDMrPHvt3Q", "module_stop"),
            ("wzvqT4UqKX8", "sceKernelLoadStartModule"),
            ("H2e8t5ScQGc", "__cxa_finalize"),
            ("YQ0navp+YIc", "puts"),
            ("0-KXaS70xy4", "pthread_getspecific"),
        ] {
            assert_eq!(of(name), nid, "{name}");
        }
    }
}
