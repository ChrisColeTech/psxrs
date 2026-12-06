#![allow(clippy::expect_used)]

//! The guest map's words against `shader::guest_map`'s layout, by hand.

use shader::guest_map::{DIRECTORY, SLOT_COUNT, SLOTS, read_bits, wanted_bits};

use super::GuestMap;

const GIB: u64 = 1 << 30;

fn word(bytes: &[u8], index: u32) -> u32 {
    let at = index as usize * 4;
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn set(bytes: &mut [u8], index: u32, value: u32) {
    let at = index as usize * 4;
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn each_gib_with_a_view_gets_its_slots() {
    // A view over the end of GiB 3 into GiB 4, one in GiB 9, one past the directory.
    let views = [
        (4 * GIB - 0x2_0000, 0x4_0000),
        (9 * GIB + 0x10_0000, 0x1_0000),
    ];
    let map = GuestMap::new(views.into_iter().chain([(9000 * GIB, 0x1_0000)]));
    assert_eq!(map.slots(), 3 * 16_384);
    // Granule 2 of GiB 4 is imported at a device address past 4 GiB.
    let device = |granule: u64| (granule == 4 * GIB + 0x2_0000).then_some(0x1_2345_0000);
    let bytes = map.bytes(0xabcd_0000_1000, device);
    assert_eq!(word(&bytes, SLOT_COUNT), 3 * 16_384);
    assert_eq!((word(&bytes, 2), word(&bytes, 3)), (0x1000, 0xabcd));
    assert_eq!(word(&bytes, DIRECTORY + 3), 1);
    assert_eq!(word(&bytes, DIRECTORY + 4), 16_384 + 1);
    assert_eq!(word(&bytes, DIRECTORY + 9), 2 * 16_384 + 1);
    assert_eq!(word(&bytes, DIRECTORY + 5), 0);
    let slot = 16_384 + 2;
    assert_eq!(word(&bytes, SLOTS + 2 * slot), 0x2345_0000);
    assert_eq!(word(&bytes, SLOTS + 2 * slot + 1), 1);
    assert_eq!(word(&bytes, SLOTS + 2 * (slot + 1)), 0);
    assert_eq!(map.granule(2 * 16_384 + 16), Some(9 * GIB + 0x10_0000));
}

#[test]
fn the_bits_a_run_sets_name_their_granules() {
    let map = GuestMap::new([(2 * GIB, GIB)]);
    let mut bytes = map.bytes(0, |_| None);
    assert!(map.granules(&bytes, false).is_empty());
    let slots = map.slots();
    // Read: slots 0 and 33; wanted: slot 16,383, the GiB's last granule.
    set(&mut bytes, read_bits(slots), 1);
    set(&mut bytes, read_bits(slots) + 1, 2);
    set(&mut bytes, wanted_bits(slots) + 511, 1 << 31);
    assert_eq!(
        map.granules(&bytes, false),
        [2 * GIB, 2 * GIB + 33 * 0x1_0000]
    );
    assert_eq!(map.granules(&bytes, true), [3 * GIB - 0x1_0000]);
    assert_eq!(GuestMap::status(&bytes), 0);
}

#[test]
fn a_map_with_no_view_still_has_slot_0() {
    let map = GuestMap::new([]);
    assert_eq!(map.slots(), 1);
    assert_eq!(map.granule(0), None);
    let bytes = map.bytes(0, |_| None);
    assert_eq!(bytes.len() as u32, 4 * shader::guest_map::words(1));
}
