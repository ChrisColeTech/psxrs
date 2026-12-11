#![allow(clippy::expect_used)]

//! A T# in memory read through DCC keys: read as it is only when every key says uncompressed.

use os::watch::Watched;
use os::{GuestAccess, RegistryError};

use super::uncompressed;
use crate::model::gfx10::descriptors::Image;

const AT: u64 = 0x10_0000;
const KEYS: u64 = 0x20_0000;

/// Memory whose key bytes are `keys`, the first of them `first`; it records each read.
struct Keys {
    first: u8,
    rest: u8,
    reads: std::sync::Mutex<Vec<(u64, usize)>>,
    /// Each write: its address, length and whether every byte was the same, which one.
    writes: std::sync::Mutex<Vec<(u64, usize, Option<u8>)>>,
}

impl GuestAccess for Keys {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads
            .lock()
            .expect("reads")
            .push((address, bytes.len()));
        bytes.fill(self.rest);
        if let Some(first) = bytes.first_mut() {
            *first = self.first;
        }
        Ok(())
    }
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let first = bytes.first().copied();
        let same = first.filter(|first| bytes.iter().all(|byte| byte == first));
        let mut writes = self.writes.lock().expect("writes");
        writes.push((address, bytes.len(), same));
        Ok(())
    }
    fn watch(&self, _: u64, _: u64, _: Option<os::watch::Stamp>) -> Watched {
        unreachable!("nothing is watched")
    }
}

/// An 8_8_8_8 T# of 1024 x 1024 in render blocks with DCC keys at `KEYS` (word 6 bit 21
/// compressed, the keys' address in words 6 and 7 as GTA VI's).
fn compressed() -> Image {
    let image = Image::from_words(compressed_words()).expect("a T#");
    assert_eq!(image.keys, KEYS);
    image
}

fn compressed_words() -> [u32; 8] {
    [
        (AT >> 8) as u32,
        56 << 20 | 3 << 30,
        0xff | 1023 << 14,
        0x91b0_0fac,
        0,
        0x0070_0000,
        0x0020_0000 | ((KEYS >> 8) as u32 & 0xff) << 24,
        (KEYS >> 16) as u32,
    ]
}

fn memory(first: u8, rest: u8) -> Keys {
    Keys {
        first,
        rest,
        reads: Default::default(),
        writes: Default::default(),
    }
}

/// All 0x00 (GTA VI's 413 s stop): the clear to transparent black. The texels become zeros
/// (8 x 8 render blocks of 64 KiB for 1024 x 1024), the keys 0xff, and the T# is read as
/// memory; nothing was written before.
#[test]
fn keys_that_all_clear_to_zero_are_decompressed_in_place() {
    let cleared = memory(0x00, 0x00);
    let image = uncompressed(&compressed(), &cleared).expect("decompressed");
    assert_eq!((image.keys, image.texture.address), (0, AT));
    let writes = cleared.writes.lock().expect("writes").clone();
    assert_eq!(
        writes,
        [(AT, 64 * 0x1_0000, Some(0)), (KEYS, 4 * 0x1000, Some(0xff))]
    );
    let mixed = memory(0x00, 0x20);
    assert!(
        uncompressed(&compressed(), &mixed).is_err(),
        "a code that is neither is refused"
    );
    assert!(mixed.writes.lock().expect("writes").is_empty());
}

/// o18: a chain of levels, every key 0x00: every level's texels and keys, in place.
#[test]
fn a_chain_of_levels_that_all_clear_to_zero_is_decompressed_whole() {
    let mut words = compressed_words();
    // Levels 0 and 1 shown (word 3 bits 16-19), the surface holding two (word 5 bits 4-7).
    words[3] |= 1 << 16;
    words[5] |= 1 << 4;
    let image = Image::from_words(words).expect("a T# of two levels");
    assert!(image.texture.levels > 1, "{:?}", image.texture);
    let cleared = memory(0x00, 0x00);
    let plain = uncompressed(&image, &cleared).expect("decompressed");
    assert_eq!(plain.keys, 0);
    let writes = cleared.writes.lock().expect("writes").clone();
    assert_eq!((writes[0].0, writes[0].2), (AT, Some(0)));
    assert!(writes[0].1 > 64 * 0x1_0000, "more than level 0: {writes:?}");
    assert_eq!((writes[1].0, writes[1].2), (KEYS, Some(0xff)));
}

/// All 0xff: the T# is read from memory without its keys; the keys read are 2 x 2 blocks of
/// 4 KiB (512 x 512 texels each).
#[test]
fn keys_that_all_say_uncompressed_are_read_as_memory() {
    let memory = memory(0xff, 0xff);
    let image = uncompressed(&compressed(), &memory).expect("uncompressed");
    assert_eq!(image.keys, 0);
    assert_eq!(image.texture.address, AT);
    assert_eq!(*memory.reads.lock().expect("reads"), [(KEYS, 4 * 0x1000)]);
}

/// GTA VI's `0xfbc97e0000` (p32, keys 0x00 x 65536 and 0xff x 32768): the blocks of the 0x00
/// keys are zeros, the others stay as memory has them, and the keys all say uncompressed. Here
/// the first key is 0x00 and the rest 0xff.
#[test]
fn keys_of_clear_and_uncompressed_blocks_decompress_the_clear_ones_in_place() {
    let mixed = memory(0x00, 0xff);
    let image = uncompressed(&compressed(), &mixed).expect("decompressed");
    assert_eq!((image.keys, image.texture.address), (0, AT));
    let writes = mixed.writes.lock().expect("writes").clone();
    assert_eq!(
        writes,
        [(AT, 256, Some(0)), (KEYS, 4 * 0x1000, Some(0xff))],
        "only the first block of 256 bytes"
    );
}

/// Any other key is refused by name with the codes found; a T# without keys reads none.
#[test]
fn any_other_key_is_refused_with_the_codes() {
    let error = uncompressed(&compressed(), &memory(0x40, 0xff)).expect_err("refused");
    let text = error.to_string();
    for part in ["0x100000", "0x200000", "0x40 x 1", "0xff x 16383"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    let mut plain = compressed();
    plain.keys = 0;
    let memory = memory(0, 0);
    uncompressed(&plain, &memory).expect("no keys");
    assert!(memory.reads.lock().expect("reads").is_empty());
}
