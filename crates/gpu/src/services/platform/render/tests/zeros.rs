#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a new target is all zeros, on physical device 1. **Each image is
//! filled with other values first** (`dirty`), so no area is zero by chance.

use ash::vk;

use super::super::RenderDevice;
use super::super::requests::{AT, RED, SIDE, device, draw};
use super::Fill;
use crate::services::new_targets::take_new_targets;
use crate::services::renderer::request::{DepthSpec, DrawRequest, TargetSpec};

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
/// The smaller target's side, which is the first draw's area, and the columns it draws.
const SMALL: u32 = 16;
const DRAWN: u32 = 4;
const DEPTH: u64 = 0x8000;
/// Where a test shows what a depth target holds.
const SHOWN: u64 = 0x20_0000;
const EQUAL: u32 = 2;

fn dirty() -> Option<RenderDevice> {
    let mut device = device()?;
    device.dirty = Some(Fill {
        color: [1.0, 0.0, 1.0, 1.0],
        depth: 0.75,
        stencil: 0x5a,
    });
    Some(device)
}

fn depth(side: u32) -> TargetSpec {
    TargetSpec {
        address: DEPTH,
        width: side,
        height: side,
        format: vk::Format::D32_SFLOAT_S8_UINT,
        levels: 1,
        level: 0,
        layers: 1,
        layer: 0,
    }
}

/// A draw over the first columns of the area that a colour and a depth target share.
fn first(color_side: u32, depth_side: u32) -> DrawRequest {
    let mut request = draw((AT, color_side), GREEN, DRAWN);
    request.depth = Some(DepthSpec {
        target: depth(depth_side),
        clear: None,
        stencil_clear: None,
    });
    let side = color_side.min(depth_side);
    (request.extent.width, request.extent.height) = (side, side);
    request.scissor.bottom = side as i32;
    request
}

fn is_drawn(x: u32, y: u32) -> bool {
    x < DRAWN && y < SMALL
}

/// Every texel of a colour target, with its place.
fn texels(device: &mut RenderDevice, at: u64) -> Vec<((u32, u32), [u8; 4])> {
    let found = device.read_target(at, SIDE, SIDE).expect("read");
    let found = found.expect("a drawn target");
    assert_eq!(found.len() as u32, SIDE * SIDE * 4);
    let places = (0..).map(|index| (index % SIDE, index / SIDE));
    places
        .zip(found.as_chunks::<4>().0.iter().copied())
        .collect()
}

/// Where the depth target holds a depth of 0.0, and where its stencil is 0.
fn zeros(device: &mut RenderDevice) -> [Vec<((u32, u32), bool)>; 2] {
    let face = vk::StencilOpState {
        compare_op: vk::CompareOp::EQUAL,
        compare_mask: 0xff,
        ..Default::default()
    };
    [false, true].map(|stencil| {
        let at = SHOWN + u64::from(stencil) * 0x1_0000;
        let mut request = draw((at, SIDE), RED, SIDE);
        request.depth = first(SIDE, SIDE).depth;
        (request.depth_test.test, request.depth_test.compare) = (!stencil, EQUAL);
        request.stencil = stencil.then_some((face, face));
        device.draw(&request).expect("the test");
        let found = texels(device, at).into_iter();
        found
            .map(|(at, texel)| (at, texel == [255, 0, 0, 255]))
            .collect()
    })
}

/// The first draw's area is only part of the colour target, which is new, or takes the place
/// of a smaller one.
#[test]
fn a_larger_colour_target_is_zero_outside_its_first_draw() {
    for replaces in [false, true] {
        let Some(mut device) = dirty() else { return };
        if replaces {
            device.draw(&first(SMALL, SMALL)).expect("the smaller one");
        }
        device.draw(&first(SIDE, SMALL)).expect("the first draw");
        for ((x, y), texel) in texels(&mut device, AT) {
            let wanted = if is_drawn(x, y) {
                [0, 255, 0, 255]
            } else {
                [0; 4]
            };
            assert_eq!(texel, wanted, "({x}, {y}), replaces: {replaces}");
        }
    }
}

/// The same for depth and stencil. A first draw that clears them still clears its own
/// rectangle, and nothing else.
#[test]
fn a_larger_depth_target_is_zero_outside_its_first_draw() {
    for (replaces, clears) in [(false, false), (true, false), (false, true)] {
        let Some(mut device) = dirty() else { return };
        if replaces {
            device.draw(&first(SMALL, SMALL)).expect("the smaller one");
        }
        let mut request = first(SMALL, SIDE);
        if let Some(depth) = request.depth.as_mut().filter(|_| clears) {
            (depth.clear, depth.stencil_clear) = (Some(0.5), Some(7));
        }
        device.draw(&request).expect("the first draw");
        for (plane, found) in zeros(&mut device).into_iter().enumerate() {
            for ((x, y), zero) in found {
                let wanted = !(clears && is_drawn(x, y));
                let case = format!("plane {plane}, replaces: {replaces}, clears: {clears}");
                assert_eq!(zero, wanted, "({x}, {y}), {case}");
            }
        }
    }
}

/// Prints what a new 1920 x 1088 target costs, zeros and all. Run it alone: the counts are the
/// process's, and it asserts nothing about time.
#[test]
fn what_a_new_target_costs() {
    let Some(mut device) = device() else { return };
    let targets = |index: u64| {
        let side = |format| TargetSpec {
            address: 0x100_0000 + index * 0x1_0000,
            width: 1920,
            height: 1088 + 8 * (index as u32 % 2),
            format,
            levels: 1,
            level: 0,
            layers: 1,
            layer: 0,
        };
        match index % 3 {
            0 => (side(vk::Format::D32_SFLOAT_S8_UINT), true),
            _ => (side(vk::Format::B8G8R8A8_UNORM), false),
        }
    };
    take_new_targets();
    for index in 0..60 {
        let (spec, depth) = targets(index);
        device.ensure(spec, depth).expect("a target");
    }
    let found = take_new_targets();
    let each = found.time / found.made as u32;
    println!("{} new 1080p targets took {each:?} each", found.made);
    assert_eq!((found.made, found.replaced), (60, 0));
    let (mut spec, depth) = targets(0);
    spec.height += 8;
    device.ensure(spec, depth).expect("another shape");
    device.ensure(spec, depth).expect("the same one");
    let found = take_new_targets();
    assert_eq!((found.made, found.replaced), (1, 1));
}

/// A new colour target whose DCC keys say it was fast cleared starts as the clear's colour
/// (`gfx10/dcc_start.rs`), where nothing has drawn; one drawn into already keeps its texels.
#[test]
fn a_fast_cleared_new_target_starts_as_its_colour() {
    let Some(mut device) = dirty() else { return };
    let mut request = first(SIDE, SIDE);
    request.color_mut().start = Some([0.0, 0.0, 1.0, 1.0]);
    device.draw(&request).expect("drawn");
    let found = texels(&mut device, AT);
    let blue = |texel: [u8; 4]| texel[2] == 255 && texel[0] == 0 && texel[3] == 255;
    for ((x, y), texel) in &found {
        assert!(*x < DRAWN || blue(*texel), "({x}, {y}) {texel:?}");
    }
    let mut again = first(SIDE, SIDE);
    again.color_mut().start = Some([1.0; 4]);
    device.draw(&again).expect("drawn again");
    let still = texels(&mut device, AT);
    assert!(
        still.iter().any(|(_, texel)| blue(*texel)),
        "not filled again"
    );
}

/// A fast clear of a target drawn into (`gfx10/dcc_fill.rs`): the draw recorded before it is
/// done first, then every texel is the clear's colour. No target there: false.
#[test]
fn a_drawn_target_is_filled_after_the_draws_before() {
    let Some(mut device) = dirty() else { return };
    device.record(&draw((AT, SIDE), RED, SIDE)).expect("red");
    assert!(device.fill_target(AT, [1.0; 4], 0).expect("filled"));
    let found = texels(&mut device, AT);
    assert!(found.iter().all(|(_, texel)| *texel == [255; 4]), "white");
    assert!(
        !device
            .fill_target(AT + 0x10_0000, [1.0; 4], 0)
            .expect("none")
    );
    assert!(!device.fill_target(AT, [1.0; 4], 1).expect("no level 1"));
}

/// Nothing has drawn into these targets, as when their first draw was refused.
#[test]
fn a_target_that_nothing_drew_into_is_zero() {
    let Some(mut device) = dirty() else { return };
    let color = first(SIDE, SIDE).color_target().expect("a colour target");
    device.ensure(color, false).expect("a colour target");
    device.ensure(depth(SIDE), true).expect("a depth target");
    let read = device.read_target(AT, SIDE, SIDE).expect("read");
    assert!(read.is_none(), "nothing was drawn");
    device.targets.get_mut(&AT).expect("the target").fresh = false;
    let found = texels(&mut device, AT);
    assert!(found.iter().all(|(_, texel)| *texel == [0; 4]));
    for found in zeros(&mut device) {
        assert!(found.iter().all(|(_, zero)| *zero));
    }
}
