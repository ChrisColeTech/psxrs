use super::{Bound, check, vk};
use crate::services::platform::render::requests::draw;
use crate::services::renderer::request::GuestRange;

fn limits() -> vk::PhysicalDeviceLimits {
    vk::PhysicalDeviceLimits {
        min_storage_buffer_offset_alignment: 16,
        max_storage_buffer_range: 256,
        ..Default::default()
    }
}

fn allowed(offset: u64, bytes: u64, import: u64) -> bool {
    let mut request = draw((0x1000, 8), [0.0; 4], 8);
    let range = GuestRange {
        base: 0x10000,
        offset,
        bytes,
        import,
        removals: 7,
        stored: Some(0x4000),
        address: 0x4000,
    };
    request.pixel.as_mut().unwrap().bound.push((3, Bound::Guest(range)));
    check(&request, &limits()).is_ok()
}

#[test]
fn stored_descriptor_must_be_nonempty_and_aligned() {
    assert!(allowed(16, 16, 32));
    assert!(!allowed(16, 0, 32));
    assert!(!allowed(15, 16, 32));
}

#[test]
fn storage_stays_inside_import_and_device_limit_without_wrapping() {
    assert!(allowed(16, 256, 272));
    assert!(!allowed(16, 256, 271));
    assert!(!allowed(16, 257, 512));
    assert!(!allowed(u64::MAX - 15, 16, 32));
}

#[test]
fn last_index_must_fit_in_its_own_allocation() {
    let mut request = draw((0x1000, 8), [0.0; 4], 8);
    for (kind, width) in [(vk::IndexType::UINT16, 2), (vk::IndexType::UINT32, 4)] {
        request.count = 3;
        request.indices = Some((vec![0; 3 * width].into(), kind));
        assert!(check(&request, &limits()).is_ok());
        request.indices = Some((vec![0; 3 * width - 1].into(), kind));
        assert!(check(&request, &limits()).is_err());
        request.count = u32::MAX;
        assert!(check(&request, &limits()).is_err());
    }
}
