//! A T# at a depth target's stencil base reads that depth target (docs/16 §5.2): a texture at
//! the plane resolves to the depth target, whose stencil aspect is then bound
//! (`stencil_views.rs`). The plane comes from `DB_STENCIL_WRITE_BASE` (`tests/descriptors.rs`).

use ash::vk;

use crate::services::renderer::request::{DepthSpec, TargetSpec};

use super::StencilPlanes;

/// First Light's main depth target and its stencil plane (run `fl3`, docs/16 §5.2).
const Z: u64 = 0x8_6b21_8000;
const PLANE: u64 = 0x8_6bb1_8000;

/// A 1920 x 1088 32-bit float depth target with stencil at `z`, its plane at `plane`.
fn depth(z: u64, plane: Option<u64>) -> DepthSpec {
    let mut spec = DepthSpec::new(TargetSpec {
        address: z,
        width: 1920,
        height: 1088,
        format: vk::Format::D32_SFLOAT_S8_UINT,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    });
    spec.stencil_plane = plane;
    spec
}

#[test]
fn a_texture_at_the_stencil_base_reads_the_depth_target() {
    let mut planes = StencilPlanes::default();
    assert_eq!(planes.depth_of(PLANE), None, "nothing drawn yet");
    planes.note(&depth(Z, Some(PLANE)));
    let found = planes.depth_of(PLANE);
    assert_eq!(found, Some(Z), "the plane reads its depth target");
    let found = planes.depth_of(Z);
    assert_eq!(found, None, "the depth plane is the target itself");
    assert_eq!(planes.depth_of(PLANE + 0x100), None);
}

#[test]
fn a_target_drawn_without_its_plane_no_longer_answers_for_it() {
    let mut planes = StencilPlanes::default();
    planes.note(&depth(Z, Some(PLANE)));
    planes.note(&depth(Z, None));
    assert_eq!(planes.depth_of(PLANE), None);
    // Another plane for the same target replaces the first.
    planes.note(&depth(Z, Some(PLANE + 0x1000)));
    assert_eq!(planes.depth_of(PLANE), None);
    assert_eq!(planes.depth_of(PLANE + 0x1000), Some(Z));
}
