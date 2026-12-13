use super::{LaneRange, Place, check, vk};
use ash::vk::Handle;

fn range() -> LaneRange {
    LaneRange {
        binding: 3,
        address: 0x8000,
        bytes: 246,
        stored: true,
        padded: Some(248),
        before: None,
    }
}

fn valid(range: LaneRange, places: &[Place]) -> bool {
    let limits = vk::PhysicalDeviceLimits {
        min_storage_buffer_offset_alignment: 16,
        max_storage_buffer_range: 256,
        ..Default::default()
    };
    check(&[range], places, 264, &limits).is_ok()
}

fn copied(length: u64) -> Place {
    Place::Copied {
        spans: vec![
            (vk::Buffer::from_raw(1), 0, 128),
            (vk::Buffer::from_raw(2), 0, length),
        ],
        slot: 16,
        size: 248,
        filled: true,
    }
}

#[test]
fn missing_place_must_not_drop_a_store_from_copy_back_or_the_watch() {
    assert!(!valid(range(), &[]));
}

#[test]
fn copies_cover_exactly_the_logical_range_not_padding_or_a_short_prefix() {
    assert!(valid(range(), &[copied(118)]));
    let mut unfilled = copied(118);
    if let Place::Copied { filled, .. } = &mut unfilled {
        *filled = false;
    }
    assert!(!valid(range(), &[unfilled]));
    assert!(!valid(range(), &[copied(117)]));
    assert!(!valid(range(), &[copied(120)]));
    assert!(!valid(range(), &[copied(u64::MAX)]));
}

#[test]
fn kept_copy_is_read_only_and_ends_at_the_scratch_boundary() {
    let kept = |slot| Place::Kept {
        slot,
        size: 248,
        filled: true,
    };
    assert!(!valid(range(), &[kept(16)]));
    let read = || LaneRange {
        stored: false,
        ..range()
    };
    assert!(valid(read(), &[kept(16)]));
    assert!(!valid(read(), &[kept(17)]));
    assert!(!valid(read(), &[kept(32)]));
    assert!(!valid(read(), &[kept(u64::MAX - 15)]));
}

#[test]
fn direct_range_includes_the_aligned_prefix() {
    let direct = |size| Place::Direct {
        buffer: vk::Buffer::from_raw(1),
        offset: 16,
        size,
        before: 2,
    };
    let shifted = || LaneRange {
        before: Some((0, 2)),
        ..range()
    };
    assert!(valid(shifted(), &[direct(248)]));
    assert!(!valid(shifted(), &[direct(247)]));
    assert!(!valid(shifted(), &[direct(257)]));
}

#[test]
fn aligned_down_binding_requires_its_real_offset_word() {
    let mut r = range();
    let mut words = [7, 8];
    assert!(super::prefix(&r, 4, Some(&mut words)).is_err());
    r.before = Some((1, 4));
    assert!(super::prefix(&r, 4, None).is_err());
    assert!(super::prefix(&r, 2, Some(&mut words)).is_err());
    assert!(super::prefix(&r, 4, Some(&mut words[..1])).is_err());
    assert_eq!(words, [7, 8]);
    super::prefix(&r, 4, Some(&mut words)).unwrap();
    assert_eq!(words, [7, 4]);
}

#[test]
fn missing_span_is_valid_only_for_an_empty_zero_filled_binding() {
    let empty = Place::Copied {
        spans: vec![],
        slot: 0,
        size: 248,
        filled: true,
    };
    assert!(!valid(range(), std::slice::from_ref(&empty)));
    let zero = LaneRange {
        bytes: 0,
        padded: Some(4),
        stored: false,
        ..range()
    };
    assert!(valid(zero, &[empty]));
}

#[test]
fn producer_snapshot_bounds_bindings_and_separates_padded_reads_from_stores() {
    let ranges: Vec<_> = (0..24)
        .map(|binding| LaneRange {
            binding,
            stored: binding == 0,
            ..range()
        })
        .collect();
    let run = super::LaneDispatch {
        key: 1,
        spirv: &[],
        groups: [2, 1, 1],
        ranges: &ranges,
        words: None,
        gds: None,
        group: None,
    };
    let places: Vec<_> = (0..24).map(|_| copied(118)).collect();
    let text = super::describe(&run, &places, 7, vk::Buffer::from_raw(5));
    assert!(text.contains("run 7 bindings 12/24"));
    assert_eq!(text.matches("read 248 store 246").count(), 1);
    assert_eq!(text.matches("read 248 store 0").count(), 11);
    assert!(!text.contains("b12 guest"));
}
