#![allow(clippy::expect_used)]

//! The size of a read-back, with no device: a copy into a buffer that is too small is never
//! made. Opt-in (`PSXRS_VULKAN=1`): a whole target taken back, four bytes or one a texel.

use ash::vk;

use super::super::super::requests::{AT, SIDE, device, draw, module};
use super::read_bytes;
use crate::services::renderer::request::StageRequest;

/// Three exports: red to 0 and 1, blue to 2. Only 0 and 2 have a target, the second blue-first
/// and blending (one plus one): each target holds its own export, and the export at 1 goes
/// nowhere. Run with the validation layer.
#[test]
fn each_export_is_drawn_into_its_own_target() {
    let Some(mut device) = device() else { return };
    let mut code = Vec::new();
    let colours = [[1.0f32, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]];
    for (register, value) in (0..).zip(colours.as_flattened()) {
        // v_mov_b32 v0 to v7, literal
        code.extend([0x7e00_02ff | register << 17, value.to_bits()]);
    }
    // exp mrt0 v0-v3; exp mrt1 v0-v3; exp mrt2 v4-v7 done vm
    code.extend([0xf800_000f, 0x0302_0100, 0xf800_001f, 0x0302_0100]);
    code.extend([0xf800_182f, 0x0706_0504, 0xbf81_0000]);
    let mut request = draw((AT, SIDE), colours[0], SIDE);
    let pixel = module(shader::ShaderStage::Pixel, &code);
    request.pixel = Some(StageRequest {
        spirv: pixel,
        bound: Vec::new(),
        trace: None,
    });
    let other = AT + 0x10_0000;
    let mut second = request.colors[0];
    (second.index, second.target.address) = (2, other);
    second.target.format = vk::Format::B8G8R8A8_UNORM;
    second.blend.enabled = true;
    second.factors = [vk::BlendFactor::ONE; 4];
    request.colors.push(second);
    device.draw(&request).expect("drawn");
    for (address, texel) in [(AT, [255, 0, 0, 255]), (other, [255, 0, 0, 255])] {
        let found = device.read_target(address, SIDE, SIDE).expect("read");
        let found = found.expect("a target");
        let texels = found.as_chunks::<4>().0;
        assert!(texels.iter().all(|it| *it == texel), "{address:#x}");
    }
}

/// A drawn target is taken whole, in its own bytes, and the device keeps it no longer: a
/// second take and a read find nothing. Run with the validation layer.
#[test]
fn a_taken_target_is_all_its_texels_and_then_gone() {
    let Some(mut device) = device() else { return };
    let formats = [
        (vk::Format::R8G8B8A8_UNORM, vec![255, 0, 128, 255]),
        (vk::Format::B8G8R8A8_UNORM, vec![128, 0, 255, 255]),
        (vk::Format::A8_UNORM_KHR, vec![255]),
        (vk::Format::R8_UNORM, vec![255]),
    ];
    for (format, texel) in formats {
        let mut request = draw((AT, SIDE), [1.0, 0.0, 128.0 / 255.0, 1.0], SIDE);
        request.color_mut().target.format = format;
        device.draw(&request).expect("drawn");
        let taken = device.take_target(AT).expect("taken").expect("a target");
        assert_eq!(
            taken.len(),
            (SIDE * SIDE) as usize * texel.len(),
            "{format:?}"
        );
        for (index, found) in taken.chunks_exact(texel.len()).enumerate() {
            assert_eq!(found, texel.as_slice(), "{format:?}: texel {index}");
        }
        assert_eq!(device.take_target(AT).expect("none"), None, "{format:?}");
        assert_eq!(device.read_target(AT, SIDE, SIDE).expect("none"), None);
    }
}

/// A target of three levels: a draw into level 1 (half level 0's size) fills only that level,
/// a fill of level 2 only that one. Taken back, the levels follow each other, level 0 first,
/// and level 0 holds the zeros a new target starts with. Run with the validation layer.
#[test]
fn a_draw_into_a_level_fills_only_that_level() {
    let Some(mut device) = device() else { return };
    let half = SIDE / 2;
    let mut request = draw((AT, half), [1.0, 0.0, 0.0, 1.0], half);
    let color = &mut request.color_mut().target;
    (color.width, color.height, color.levels, color.level) = (SIDE, SIDE, 3, 1);
    device.draw(&request).expect("drawn");
    assert!(
        device
            .fill_target(AT, [0.0, 0.0, 1.0, 1.0], 2)
            .expect("filled")
    );
    let taken = device.take_target(AT).expect("taken").expect("a target");
    let sizes = [SIDE, half, half / 2].map(|side| (side * side * 4) as usize);
    assert_eq!(taken.len(), sizes.iter().sum::<usize>());
    let (zero, rest) = taken.split_at(sizes[0]);
    let (one, two) = rest.split_at(sizes[1]);
    assert!(zero.iter().all(|byte| *byte == 0), "level 0");
    let red = one.as_chunks::<4>().0.iter();
    assert!(
        red.clone().all(|texel| *texel == [255, 0, 0, 255]),
        "level 1"
    );
    assert_eq!(red.count(), (half * half) as usize);
    let blue = two.as_chunks::<4>().0.iter();
    assert!(
        blue.clone().all(|texel| *texel == [0, 0, 255, 255]),
        "level 2"
    );
}

/// A target of eight bytes a texel (`R32G32_SFLOAT`) is refused by name. It used to get a
/// buffer for four, half of what the copy writes.
#[test]
fn only_targets_of_four_bytes_a_texel_are_read_back() {
    let (width, height) = (64, 32);
    let extent = vk::Extent2D { width, height };
    let bytes = read_bytes(vk::Format::R32_SFLOAT, extent).expect("a size");
    assert_eq!(bytes, 64 * 32 * 4);
    for format in [vk::Format::R32G32_SFLOAT, vk::Format::R16_SFLOAT] {
        let error = read_bytes(format, extent).expect_err("refused").to_string();
        let named = format!("reading back a target of format {format:?}");
        assert!(error.contains(&named), "{format:?}: {error}");
    }
}

/// A depth target's stencil plane is read back whole, a byte a texel, and the target stays: a
/// draw after it still finds it. Run with the validation layer.
#[test]
fn a_stencil_plane_is_read_back_and_the_target_stays() {
    use crate::services::renderer::request::{DepthSpec, TargetSpec};
    let Some(mut device) = device() else { return };
    let depth = TargetSpec {
        address: 0x8000,
        width: SIDE,
        height: SIDE,
        format: vk::Format::D32_SFLOAT_S8_UINT,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    };
    let mut request = draw((AT, SIDE), [1.0, 0.0, 0.0, 1.0], SIDE);
    request.depth = Some(DepthSpec {
        target: depth,
        clear: Some(0.5),
        stencil_clear: Some(7),
        stencil_plane: None,
    });
    device.draw(&request).expect("drawn");
    let planes = device
        .read_stencil(0x8000)
        .expect("read")
        .expect("a stencil");
    assert_eq!(planes.len(), (SIDE * SIDE) as usize);
    assert!(planes.iter().all(|byte| *byte == 7), "{:?}", &planes[..8]);
    assert_eq!(
        device.read_stencil(AT).expect("none"),
        None,
        "a colour target"
    );
    device.draw(&request).expect("the target stays");
}

/// A dispatch filled a stencil plane's memory (`renderer/gfx10/stencil_fill.rs`): every texel
/// of the device's plane becomes that value, after the draws before it, and the depth stays.
/// A colour target and an unknown address: false. Run with the validation layer.
#[test]
fn a_stencil_plane_is_filled_and_the_depth_stays() {
    use crate::services::renderer::request::{DepthSpec, TargetSpec};
    let Some(mut device) = device() else { return };
    let depth = TargetSpec {
        address: 0x8000,
        width: SIDE,
        height: SIDE,
        format: vk::Format::D32_SFLOAT_S8_UINT,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    };
    let mut request = draw((AT, SIDE), [1.0, 0.0, 0.0, 1.0], SIDE);
    request.depth = Some(DepthSpec {
        target: depth,
        clear: Some(0.5),
        stencil_clear: Some(7),
        stencil_plane: None,
    });
    device.draw(&request).expect("drawn");
    assert!(device.fill_stencil(0x8000, 0x2a).expect("filled"));
    let planes = device
        .read_stencil(0x8000)
        .expect("read")
        .expect("a stencil");
    assert!(
        planes.iter().all(|byte| *byte == 0x2a),
        "{:?}",
        &planes[..8]
    );
    assert!(!device.fill_stencil(AT, 1).expect("a colour target"));
    assert!(!device.fill_stencil(0x7000, 1).expect("none"));
    device.draw(&request).expect("the target stays");
}
