#![allow(clippy::expect_used)]

//! Two T#s of one surface, each showing another level view: a dispatch binds them as one
//! device image at the larger view, so it can write mip 0 and mip 1 of that surface (Second
//! Son's `c6e8de8c`, docs/waves/M7.md §19). No device: the surfaces' keys alone.

use ash::vk;

use super::{DispatchImage, Surface, surfaces};
use crate::services::renderer::request::{StoredKey, TextureView};

const AT: u64 = 0x8f95_3200;

/// A stored binding of the surface at `AT`, showing `levels` levels from mip 0.
fn binding(index: u32, levels: u32) -> DispatchImage {
    DispatchImage {
        binding: index,
        element: 0,
        key: StoredKey {
            address: AT,
            format: vk::Format::R32_UINT,
            extent: vk::Extent3D {
                width: 256,
                height: 256,
                depth: 1,
            },
            volume: false,
            line: false,
            levels,
            layers: 1,
        },
        view: TextureView {
            kind: vk::ImageViewType::TYPE_2D,
            channels: vk::ComponentMapping::default(),
            levels: (0, levels),
            layers: (0, 1),
        },
        stored: true,
        read: false,
        atomic: false,
        target: None,
        texels: None,
    }
}

fn one<'a>(surfaces: &'a [Surface<'a>]) -> (&'a StoredKey, &'a [&'a DispatchImage]) {
    assert_eq!(surfaces.len(), 1, "one surface");
    let (key, bindings) = &surfaces[0];
    (key, bindings)
}

#[test]
fn two_level_views_of_one_surface_are_one_image_at_the_larger_view() {
    let images = [binding(0, 1), binding(1, 2)];
    let surfaces = surfaces(&images).expect("one surface");
    let (key, bindings) = one(&surfaces);
    assert_eq!(key.levels, 2, "the larger level view");
    assert_eq!(bindings.len(), 2, "both bindings kept");
    assert_eq!(bindings[0].binding, 0);
    assert_eq!(bindings[1].binding, 1);
}

#[test]
fn another_shape_at_the_same_address_is_refused_by_name() {
    let mut other = binding(1, 2);
    other.key.extent.width = 128;
    let error = match surfaces(&[binding(0, 1), other]) {
        Err(error) => error,
        Ok(_) => panic!("another shape was not refused"),
    };
    let text = error.to_string();
    assert!(text.contains("0x8f953200"), "{text}");
}

#[test]
fn a_kept_image_covers_every_view_of_its_surface_but_not_a_larger_one() {
    let full = binding(0, 3).key;
    assert!(full.covers(&binding(0, 1).key));
    assert!(full.covers(&binding(0, 3).key));
    assert!(!binding(0, 1).key.covers(&full));
    let mut elsewhere = binding(0, 1).key;
    elsewhere.address += 0x1000;
    assert!(!full.covers(&elsewhere));
}
