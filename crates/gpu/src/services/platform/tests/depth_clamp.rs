//! The structures' layouts on a 64-bit target, worked out from the header's C declarations: an
//! enum, a `VkBool32` and a float have 4 bytes each, and a pointer has 8 and is aligned to 8.

use std::mem::{align_of, offset_of, size_of};

use ash::vk;

use super::{CREATE_INFO, ClampInfo, FEATURES, Features, NAME, Range};

#[test]
fn the_feature_structure_has_the_headers_layout_and_values() {
    assert_eq!((size_of::<Features>(), align_of::<Features>()), (24, 8));
    assert_eq!(offset_of!(Features, s_type), 0);
    assert_eq!(offset_of!(Features, p_next), 8);
    assert_eq!(offset_of!(Features, depth_clamp_control), 16);
    assert_eq!(FEATURES.as_raw(), 1_000_582_000);
    for on in [true, false] {
        let features = Features::new(on);
        assert_eq!(features.s_type, FEATURES);
        assert!(features.p_next.is_null());
        assert_eq!(features.depth_clamp_control, vk::Bool32::from(on));
        assert_eq!(features.is_on(), on);
    }
    assert_eq!(NAME, c"VK_EXT_depth_clamp_control");
}

#[test]
fn the_pipeline_structures_have_the_headers_layout_and_values() {
    assert_eq!((size_of::<Range>(), align_of::<Range>()), (8, 4));
    assert_eq!(offset_of!(Range, least), 0);
    assert_eq!(offset_of!(Range, greatest), 4);
    assert_eq!((size_of::<ClampInfo>(), align_of::<ClampInfo>()), (32, 8));
    assert_eq!(offset_of!(ClampInfo, s_type), 0);
    assert_eq!(offset_of!(ClampInfo, p_next), 8);
    assert_eq!(offset_of!(ClampInfo, mode), 16);
    assert_eq!(offset_of!(ClampInfo, range), 24);
    assert_eq!(CREATE_INFO.as_raw(), 1_000_582_001);
    let range = Range::new([0.25f32, 1.0].map(f32::to_bits));
    assert_eq!((range.least, range.greatest), (0.25, 1.0));
    let info = ClampInfo::new(&range);
    assert_eq!((info.s_type, info.mode), (CREATE_INFO, 1));
    assert!(info.p_next.is_null() && std::ptr::eq(info.range, &range));
}
