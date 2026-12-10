//! The aspect a texture over a drawn target shows: a T# at a depth target's stencil base shows
//! its stencil aspect (docs/16 §5.2), one at the target's own address the depth plane alone.

use ash::vk;

use super::shown_aspect;
use crate::model::descriptors::Texture;

const Z: u64 = 0x8_6b21_8000;
const PLANE: u64 = 0x8_6bb1_8000;

/// A 1920 x 1080 2D T# at `address` of data format `data` and number format 4 (UINT), as
/// First Light's lighting kernel reads the plane (binding 14, docs/16 §5.2).
fn texture(address: u64, data: u32) -> Texture {
    Texture::from_words([
        (address >> 8) as u32,
        (address >> 40) as u32 | data << 20 | 4 << 26,
        1919 | 1079 << 14,
        9 << 28,
        0,
        0,
        0,
        0,
    ])
}

const DEPTH_STENCIL: vk::ImageAspectFlags = vk::ImageAspectFlags::from_raw(
    vk::ImageAspectFlags::DEPTH.as_raw() | vk::ImageAspectFlags::STENCIL.as_raw(),
);

#[test]
fn a_t_sharp_at_the_stencil_base_binds_the_stencil_aspect() {
    assert_eq!(texture(PLANE, 1).address, PLANE);
    let shown = shown_aspect(DEPTH_STENCIL, Z, &texture(PLANE, 1)).expect("the plane");
    assert_eq!(shown, vk::ImageAspectFlags::STENCIL);
    let shown = shown_aspect(DEPTH_STENCIL, Z, &texture(Z, 4)).expect("the depth");
    assert_eq!(
        shown,
        vk::ImageAspectFlags::DEPTH,
        "the depth plane alone, as before"
    );
    let color = vk::ImageAspectFlags::COLOR;
    assert_eq!(
        shown_aspect(color, Z, &texture(Z, 4)).expect("a colour"),
        color
    );
}

#[test]
fn only_a_depth_stencil_target_shows_its_plane() {
    // A target with no stencil plane shows itself whatever the T#'s address says (kept
    // tables and tests bind T#s whose address is not the target's).
    let depth = vk::ImageAspectFlags::DEPTH;
    let shown = shown_aspect(depth, Z, &texture(PLANE, 1)).expect("the depth");
    assert_eq!(shown, depth);
    let color = vk::ImageAspectFlags::COLOR;
    let shown = shown_aspect(color, Z, &texture(0, 10)).expect("a colour");
    assert_eq!(shown, color);
    // A 32-bit T# at the plane would read another layout than a byte a texel.
    assert!(shown_aspect(DEPTH_STENCIL, Z, &texture(PLANE, 4)).is_err());
}
