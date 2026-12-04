#![allow(clippy::expect_used)]

//! Draw requests from synthetic command words, with no device. The device tests
//! (`gfx10_frame`) draw them.

use ash::vk;

use super::super::htile::Use;
use super::super::pending::covers;
use super::scene::words::*;
use super::scene::{
    KILLING_AT, SIZE, SOLID_AT, TARGET, and, build, build_on, colored, rectangle, refused,
};

/// The texture starts outside a new target, but its complete range reaches into it. A skip
/// must retain that length: checking only its address (or zero bytes) would accept this draw.
#[test]
fn ps5_own_new_target_check_uses_the_whole_texture_range() {
    use crate::model::gfx10::descriptors::Image;
    use crate::services::renderer::request::{Bound, TextureBytes, TextureSpec};
    let mut made = build(&colored()).expect("request").expect("draw");
    let at = TARGET - 256;
    let words = [
        (at >> 8) as u32,
        (at >> 40) as u32 | 56 << 20 | 3 << 30,
        15 | 7 << 14,
        0x9000_0fac,
        0,
        0,
        0,
        0,
    ];
    let texture = Image::from_words(words)
        .expect("PS5 descriptor")
        .in_memory()
        .expect("linear");
    let (key, view) =
        crate::services::renderer::textures::texture(&texture, shader::ImageShape::Plane)
            .expect("texture");
    let length = key.surface.layout().expect("layout").bytes as usize;
    assert_eq!(length, 2048);
    made.request.vertex.bound.push((
        0,
        Bound::Texture(TextureSpec {
            key,
            view,
            bytes: TextureBytes::New(vec![0; length]),
            stamp: None,
        }),
    ));
    let error = super::apart(&made.request.vertex, &made.targets).expect_err("new-target alias");
    assert!(
        error.to_string().contains("are in the render target"),
        "{error}"
    );
    assert!(super::apart(&made.request.vertex, &[]).is_ok());
}

const DEPTH: u64 = 0x1_8201_0000;
const STENCIL: u64 = 0x1_8301_0000;

/// Both modules ask to keep NaN, infinity and -0.0 (execution mode 4461 for 32 bits) exactly
/// when the device can.
#[test]
fn both_modules_keep_special_floats_only_on_a_device_that_can() {
    for preserves in [true, false] {
        let made = build_on(&colored(), preserves).expect("a request");
        let request = made.expect("pixels").request;
        let pixel = request.pixel.expect("a pixel program");
        for spirv in [request.vertex.spirv, pixel.spirv] {
            let mut modes = spirv.windows(4);
            let asks = modes.any(|it| it[0] == 4 << 16 | 16 && it[2..] == [4461, 32]);
            assert_eq!(asks, preserves);
        }
    }
}

#[test]
fn a_colour_draw_has_its_full_address_its_channel_order_and_its_rectangles() {
    let made = build(&colored()).expect("a request").expect("pixels");
    let request = made.request;
    let target = request.color.expect("a colour target");
    let size = (target.width, target.height);
    assert_eq!((target.address, size), (TARGET, SIZE));
    assert_eq!(target.format, vk::Format::B8G8R8A8_UNORM);
    assert!(request.geometry.is_some(), "a geometry stage makes them");
    assert!(request.pixel.is_some() && request.depth.is_none());
    let view = request.viewport;
    assert_eq!((view.y, view.height), (64.0, -64.0), "y points up");
    let area = request.scissor;
    assert_eq!((area.left, area.right, area.bottom), (0, 128, 64));
    assert_eq!(made.targets.len(), 1);
    // Order 0 is red first.
    let packets = and(colored(), color(TARGET, SIZE, 0, 0));
    let made = build(&packets).expect("a request").expect("pixels");
    let format = made.request.color.map(|target| target.format);
    assert_eq!(format, Some(vk::Format::R8G8B8A8_UNORM));
}

/// The title's depth control: every test and the depth write are off.
#[test]
fn depth_control_0x7007b0_uses_no_depth_surface() {
    let surface = depth(DEPTH, STENCIL, SIZE, 0);
    let packets = and(and(colored(), surface), context(0x200, &[0x0070_07b0]));
    let made = build(&packets).expect("a request").expect("pixels");
    let request = made.request;
    assert!(request.depth.is_none());
    assert!(!request.depth_test.test && !request.depth_test.write);
    // Each bit that turns something on that isn't built is refused.
    for (bit, named) in [(1, "stencil test"), (8, "bounds"), (1 << 30, "conditional")] {
        let set = context(0x200, &[0x0070_07b0 | bit]);
        let packets = and(and(colored(), depth(DEPTH, STENCIL, SIZE, 0)), set);
        refused(&packets, &[named, "0x200"]);
    }
}

/// A clear writes its value whatever the draw's own tests and depth are. The inherited pixel
/// program, which only exports colour, is left out: with its registers unset, it can't be run.
#[test]
fn a_depth_clear_replaces_both_planes_and_runs_no_pixel_program() {
    let clear = [
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        shader(8, &[(SOLID_AT >> 8) as u32, 0]),
        shader(6, &[2]),
        no_color(),
        depth(DEPTH, STENCIL, SIZE, 0x4000_0000),
        clears(0.75, 0x21),
        context(0x200, &[0x777]),
    ]
    .to_vec();
    let made = build(&clear).expect("HTILE makes no difference");
    let made = made.expect("pixels");
    let request = made.request;
    assert!(request.pixel.is_none() && request.color.is_none());
    assert_eq!(request.depth.expect("depth").target.address, DEPTH);
    let test = request.depth_test;
    assert_eq!((test.test, test.write, test.compare), (true, true, 7));
    let view = request.viewport;
    assert_eq!((view.min_depth, view.max_depth), (0.75, 0.75));
    let (front, back) = request.stencil.expect("stencil");
    let values = (front.reference, front.write_mask, back.reference);
    assert_eq!(values, (0x21, 0xff, 0x21));
    assert_eq!(made.targets[0].layout.htile, 0x4000_0000);
    // A program that could leave pixels out.
    let killing = [shader(8, &[(KILLING_AT >> 8) as u32, 0]), shader(6, &[3])];
    let packets = and(clear.clone(), killing.concat());
    refused(&packets, &["could do something", "v_cmpx_gt_u32"]);
    // And one that the register says runs anyway.
    let runs = and(clear.clone(), context(0x203, &[0x400]));
    refused(&runs, &["0x203", "0x400"]);
    // Only one rectangle that passed every texel of the surface has cleared all of it.
    let target = made.targets[0];
    let all = u64::from(SIZE.0 * SIZE.1);
    assert_eq!(made.htile, Some(Use::Clears(target)));
    assert!(covers(&request, &target, Some(all)));
    for passed in [None, Some(0), Some(all - 1), Some(all + 1)] {
        assert!(!covers(&request, &target, passed), "{passed:?}");
    }
    // Two rectangles, or triangles, could pass that many and leave a hole.
    let mut other = request;
    other.instances = 2;
    assert!(!covers(&other, &target, Some(all)));
    (other.instances, other.count) = (1, 6);
    assert!(!covers(&other, &target, Some(all)));
    (other.count, other.geometry) = (3, None);
    assert!(!covers(&other, &target, Some(all)));
    // A test. Whether it may be drawn is checked when it is (`htile`), so building it only
    // finds that nothing was drawn there. With stencil in HTILE, it is refused here.
    let tests = [context(0, &[0]), context(0x200, &[0x76])].concat();
    let tests = and(clear.clone(), tests);
    refused(&tests, &["nothing was drawn there", "0x182010000"]);
    let inside = context(0x11, &[0x181]);
    let named = "keeps stencil in its HTILE at 0x40000000";
    refused(&and(tests, inside.clone()), &[named, "0x11 is 0x181"]);
    // Its clear is drawn, and never counts as a full one.
    let made = build(&and(clear, inside)).expect("a clear");
    assert_eq!(made.expect("pixels").htile, None);
}
