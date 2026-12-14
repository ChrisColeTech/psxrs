use super::*;
use crate::services::platform::LaneRange;

#[test]
fn retain_slot_size_and_guest_padding_separately_from_direct_prefix() {
    let mut range = LaneRange {
        binding: 6,
        address: 0x8_691a_7b20,
        bytes: 6,
        stored: true,
        padded: Some(7),
        before: None,
    };
    let copy = Place::Copied {
        spans: vec![(vk::Buffer::from_raw(1), 0, 6)],
        slot: 128,
        size: 8,
        filled: true,
    };
    let b = binding((&range, &copy));
    assert_eq!((b.index, b.guest), (6, range.address));
    assert_eq!(
        (b.logical, b.padded, b.offset, b.size),
        (6, Some(7), 128, 8)
    );
    assert!(b.stored);
    assert_eq!(
        b.place,
        Placement::Copy {
            spans: 1,
            filled: true
        }
    );
    range.stored = false;
    let kept = Place::Kept {
        slot: 128,
        size: 8,
        filled: true,
    };
    let b = binding((&range, &kept));
    assert!(!b.stored);
    assert_eq!((b.offset, b.size), (128, 8));
    assert_eq!(b.place, Placement::Kept { filled: true });
    range.padded = None;
    let direct = Place::Direct {
        buffer: vk::Buffer::from_raw(9),
        before: 2,
        offset: 16,
        size: 8,
    };
    let b = binding((&range, &direct));
    assert_eq!((b.guest, b.offset, b.size), (range.address, 16, 8));
    assert_eq!(
        b.place,
        Placement::Direct {
            buffer: 9,
            prefix: 2
        }
    );
}
