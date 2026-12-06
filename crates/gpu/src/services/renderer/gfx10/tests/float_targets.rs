#![allow(clippy::expect_used)]

//! GTA VI's 16_16_16_16 float colour target (m7: `CB_COLOR0_INFO` `0x40730`, format 12, number
//! type 7, `ROUND_MODE` set), with no device.

use ash::vk;

use super::scene::words::*;
use super::scene::{SIZE, TARGET, and, build, rectangle, refused};
use crate::model::gfx10::surfaces::Format;

/// The draw of `colored`, with this colour info word.
fn with_info(info: u32) -> Vec<Vec<u32>> {
    let draw = vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        pixel(super::scene::SOLID_AT, 2, 4, &[0; 4]),
        color(TARGET, SIZE, 27, 0),
    ];
    and(draw, context(0x31c, &[info]))
}

#[test]
fn a_target_of_four_16_bit_floats_is_drawn_into() {
    let made = build(&with_info(0x0004_0730))
        .expect("built")
        .expect("pixels");
    let color = made.request.color.expect("a colour target");
    assert_eq!(color.format, vk::Format::R16G16B16A16_SFLOAT);
    let [target] = made.targets.as_slice() else {
        panic!("one target");
    };
    assert_eq!(target.layout.format.texel_bytes(), 8);
    let float = Format::Color {
        data: 12,
        number: 7,
        order: 0,
    };
    assert_eq!(target.layout.format, float);
    // Without `ROUND_MODE` too; with DCC, another order, or `ROUND_MODE` on unorm, refused.
    assert!(build(&with_info(0x0730)).is_ok());
    refused(&with_info(0x1004_0730), &["format 12", "0x31c"]);
    refused(&with_info(0x0004_0f30), &["format 12", "order 1"]);
    refused(&with_info(0x0004_8028), &["0x31c"]);
}
