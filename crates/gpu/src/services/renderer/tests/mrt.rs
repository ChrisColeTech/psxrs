//! A gfx7 draw with more than one colour target (docs/waves/M7.md §14.2): every bound target
//! is attached at its export index, each with its own channel order and write mask.

use ash::vk;

use crate::constants::registers::*;
use crate::model::Registers;
use crate::model::draw_state::color_target;

use super::{colors, targets};
use crate::services::renderer::color_order;

fn registers(writes: &[(u32, &[u32])]) -> Registers {
    let mut registers = Registers::new().expect("registers");
    for (first, values) in writes {
        registers.write(*first, values).expect("write");
    }
    registers
}

/// A 1920 x 1088 target of `format` and `number_type` in `swap`, at `address`.
fn target(address: u32, (format, number_type): (u32, u32), swap: u32) -> Vec<u32> {
    // pitch 1920 bytes, 1088 rows of it, info format/number type/swap, tile mode 14.
    let pitch = 1920 / 8 - 1;
    let slice = 1088 * 1920 / 64 - 1;
    let info = format << 2 | number_type << 8 | swap << 11;
    vec![address, pitch, slice, 0, info, 14]
}

/// Two targets are both bound, at their own indices; the second's alternate swap moves only
/// its own order and write mask.
#[test]
fn every_bound_colour_target_is_attached_at_its_index() {
    let (first, second) = (target(0x1000, (10, 0), 0), target(0x8000, (12, 7), 1));
    let state = registers(&[
        (COLOR_0_BASE, &first),
        (COLOR_0_BASE + COLOR_TARGET_STRIDE, &second),
        (COLOR_CONTROL, &[1 << 4]),
        (COLOR_TARGET_MASK, &[0b0100_0001]),
    ]);
    let found = colors(&state).expect("targets");
    assert_eq!(found.len(), 2);
    let indices: Vec<u32> = found.iter().map(|(index, _)| *index).collect();
    assert_eq!(indices, vec![0, 1]);
    assert_eq!(found[0].1.format, vk::Format::R8G8B8A8_UNORM);
    assert_eq!(found[1].1.format, vk::Format::R16G16B16A16_SFLOAT);
    assert_eq!(color_order::orders(&state)[0], shader::COLOR_IN_ORDER);
    assert_eq!(color_order::orders(&state)[1], shader::COLOR_SWAPPED_ORDER);
    // Target 0's mask keeps its channel; target 1's moves through its swap.
    assert_eq!(color_order::blend(&state, 0).write_mask, 0b0001);
    assert_eq!(color_order::blend(&state, 1).write_mask, 0b0001);
    let extent = targets(&state).expect("a draw").expect("targets").extent;
    assert_eq!((extent.width, extent.height), (1920, 1088));
    assert!(color_target(&state, 2).is_none());
}

/// A draw with no colour target at index 0 but one at index 1 still draws into index 1 (the
/// place no output has stays unattached).
#[test]
fn a_target_above_an_unbound_index_keeps_its_place() {
    let state = registers(&[
        (
            COLOR_0_BASE + COLOR_TARGET_STRIDE,
            &target(0x2000, (10, 0), 0),
        ),
        (COLOR_CONTROL, &[1 << 4]),
    ]);
    let found = colors(&state).expect("targets");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, 1);
}
