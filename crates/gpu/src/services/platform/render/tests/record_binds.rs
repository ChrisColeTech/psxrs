//! What a pass's draws bound (`record_binds.rs`).

use ash::vk;
use ash::vk::Handle;

use super::Binds;

fn rect(width: u32) -> vk::Rect2D {
    vk::Rect2D::default().extent(vk::Extent2D { width, height: 8 })
}

/// The first of each is bound, an equal one after it is not, a different one is, and so is
/// the first one again after it.
#[test]
fn only_what_differs_from_the_draw_before_is_bound() {
    let mut binds = Binds::default();
    let (one, two) = (vk::Pipeline::from_raw(1), vk::Pipeline::from_raw(2));
    assert_eq!(
        [one, one, two, one].map(|it| binds.pipeline(it)),
        [true, false, true, true]
    );
    assert_eq!(
        [8, 8, 9].map(|it| binds.scissor(rect(it))),
        [true, false, true]
    );
    let blends = [
        [0.0; 4],
        [0.0; 4],
        [-0.0, 0.0, 0.0, 0.0],
        [f32::NAN; 4],
        [f32::NAN; 4],
    ];
    assert_eq!(
        blends.map(|it| binds.blend(&it)),
        [true, false, true, true, false]
    );
    let buffer = vk::Buffer::from_raw(5);
    let width = vk::IndexType::UINT16;
    let indices = [(buffer, 0, width), (buffer, 0, width), (buffer, 4, width)];
    assert_eq!(
        indices.map(|(b, o, w)| binds.index(b, o, w)),
        [true, false, true]
    );
}

/// Streams are equal only when every buffer, offset and size is, and as many.
#[test]
fn streams_are_bound_again_when_any_part_of_them_differs() {
    let mut binds = Binds::default();
    let (a, b) = (vk::Buffer::from_raw(1), vk::Buffer::from_raw(2));
    assert!(binds.vertex(&[a, b], &[0, 16], &[16, 32]));
    assert!(!binds.vertex(&[a, b], &[0, 16], &[16, 32]));
    assert!(binds.vertex(&[a, b], &[0, 16], &[16, 48]));
    assert!(binds.vertex(&[a], &[0], &[16]));
    assert!(binds.vertex(&[a, b], &[0, 16], &[16, 48]));
}
