use ash::vk;

use super::super::super::request::{Bound, DepthSpec, StageRequest, StreamBytes, TargetSpec};
use super::{kinds, listed};
use crate::services::kept::Shared;

fn spec(address: u64, format: vk::Format) -> TargetSpec {
    TargetSpec {
        address,
        width: 1920,
        height: 1088,
        format,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    }
}

const COLOR: u64 = 0x5000_0000;
const Z: u64 = 0x6000_0000;
const PLANE: u64 = 0x6100_0000;
const OTHER: u64 = 0x7000_0000;

#[test]
fn drawn_targets_come_first_and_a_sampled_one_is_listed_once() {
    let color = spec(COLOR, vk::Format::R16G16B16A16_SFLOAT);
    let depth = DepthSpec::new(spec(Z, vk::Format::D32_SFLOAT_S8_UINT));
    // The draw samples its own depth, another target twice, and its own colour.
    let sampled = [(Z, Z), (OTHER, OTHER), (OTHER, OTHER), (COLOR, COLOR)];
    let all = listed(&[color], Some(&depth), &sampled);
    assert_eq!(
        all,
        vec![
            (COLOR, 0, Some((color, false))),
            (Z, 0, Some((depth.target, true))),
            (OTHER, 0, None),
        ]
    );
}

#[test]
fn a_texture_at_a_stencil_plane_names_the_plane_of_its_depth_target() {
    // A depth target only sampled: once as its depth, once through its stencil plane.
    let all = listed(&[], None, &[(Z, Z), (Z, PLANE)]);
    assert_eq!(all, vec![(Z, PLANE, None)]);
    // The draw's own depth target keeps the plane its registers name.
    let mut depth = DepthSpec::new(spec(Z, vk::Format::D32_SFLOAT_S8_UINT));
    depth.stencil_plane = Some(PLANE);
    let all = listed(&[], Some(&depth), &[(Z, PLANE)]);
    assert_eq!(all, vec![(Z, PLANE, Some((depth.target, true)))]);
}

#[test]
fn a_stages_bindings_are_counted_by_kind() {
    let stage = StageRequest {
        spirv: Shared::from(Vec::<u32>::new()),
        bound: vec![
            (0, Bound::Words(vec![0; 16])),
            (1, Bound::Storage(StreamBytes::Read(vec![0; 8]))),
            (2, Bound::Storage(StreamBytes::Read(vec![0; 8]))),
        ],
        trace: None,
    };
    assert_eq!(kinds(&stage), "2 copied buffer, 1 words");
}
