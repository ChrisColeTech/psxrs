use ash::vk;
use shader::{COLOR_IN_ORDER, COLOR_SWAPPED_ORDER};

use super::{format, order, ordered};
use crate::model::draw_state::ColorTarget;
use crate::model::pipeline_state::blend_equation;

fn target(format: u32, number_type: u32, component_swap: u32) -> ColorTarget {
    ColorTarget {
        address: 0x8_fce0_0000,
        pitch: 1920,
        height: 1088,
        format,
        number_type,
        component_swap,
        tile_mode: Some(14),
    }
}

/// Second Son's 16_16_16_16 float target in the alternate swap is drawn as the plain format
/// with the channels moved; what has a blue-first device format keeps it, in order.
#[test]
fn a_wide_four_channel_target_in_the_alternate_swap_moves_its_channels() {
    let second_son = target(12, 7, 1);
    assert_eq!(order(&second_son), COLOR_SWAPPED_ORDER);
    let found = format(&second_son).expect("a format");
    assert_eq!(found, vk::Format::R16G16B16A16_SFLOAT);
    let wide = format(&target(14, 7, 1)).expect("a format");
    assert_eq!(wide, vk::Format::R32G32B32A32_SFLOAT);
    let bytes = target(10, 0, 1);
    assert_eq!(order(&bytes), COLOR_IN_ORDER);
    let found = format(&bytes).expect("a format");
    assert_eq!(found, vk::Format::B8G8R8A8_UNORM);
    for swap in [2, 3] {
        let error = format(&target(12, 7, swap)).expect_err("refused");
        let part = format!("data format 12, number type 7, component swap {swap}");
        assert!(error.to_string().contains(&part), "{error}");
    }
}

/// The write mask names the program's channels: the device's first channel takes the
/// program's third, so it is written when the program's blue is.
#[test]
fn the_write_mask_moves_with_the_channels() {
    let mask = |mask: u32, order| ordered(blend_equation(0, mask), order).write_mask;
    assert_eq!(mask(0b0100, COLOR_SWAPPED_ORDER), 0b0001);
    assert_eq!(mask(0b0001, COLOR_SWAPPED_ORDER), 0b0100);
    assert_eq!(mask(0b1010, COLOR_SWAPPED_ORDER), 0b1010);
    assert_eq!(mask(0b0111, COLOR_IN_ORDER), 0b0111);
}
