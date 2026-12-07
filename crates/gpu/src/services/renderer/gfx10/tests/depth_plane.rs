//! The one depth a plane without HTILE holds (`depth_plane.rs`), by format.

use super::plane_depth;
use crate::model::gfx10::surfaces::Format;

fn words(depth: f32, count: usize) -> Vec<u8> {
    depth.to_le_bytes().repeat(count)
}

#[test]
fn z32_float_texels_that_are_all_one_value_in_range_are_that_depth() {
    for depth in [0.0f32, 0.25, 1.0] {
        let held = words(depth, 16);
        assert_eq!(plane_depth(&held, Format::Depth(3)), Ok(depth));
    }
}

#[test]
fn z16_texels_are_unorm() {
    let held = 0x8000u16.to_le_bytes().repeat(8);
    let depth = plane_depth(&held, Format::Depth(1)).expect("one value");
    assert!((depth - 0x8000 as f32 / 65535.0).abs() < f32::EPSILON);
}

#[test]
fn a_plane_of_two_values_an_out_of_range_depth_or_another_format_is_refused() {
    let mut held = words(0.5, 16);
    held[8..12].copy_from_slice(&0.75f32.to_le_bytes());
    let error = plane_depth(&held, Format::Depth(3)).expect_err("two values");
    assert!(error.contains("at byte 0x8"), "{error}");
    let error = plane_depth(&words(1.5, 4), Format::Depth(3)).expect_err("above 1");
    assert!(error.contains("outside [0, 1]"), "{error}");
    let error = plane_depth(&words(f32::NAN, 4), Format::Depth(3)).expect_err("not a number");
    assert!(error.contains("outside [0, 1]"), "{error}");
    let error = plane_depth(&words(0.5, 4), Format::Depth(2)).expect_err("another format");
    assert!(error.contains("not Z_32_FLOAT or Z_16"), "{error}");
    assert!(plane_depth(&[], Format::Depth(3)).is_err(), "empty");
}
