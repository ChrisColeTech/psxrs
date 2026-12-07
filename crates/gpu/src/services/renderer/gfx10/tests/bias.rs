#![allow(clippy::expect_used)]

//! A draw's depth bias (`bias.rs`): GTA VI's shadow draws set `PA_SU_SC_MODE_CNTL` bits 11 and
//! 12 with a clamp in `0x2df` (0x3ac49ba6, run p26diag). With no device.

use super::super::build::scene::words::*;
use super::super::build::scene::{SIZE, and, build_over, colored};
use crate::model::gfx10::surfaces::{DEPTH_BLOCKS, Format, Layout, Rendered, Target};

const DEPTH: u64 = 0x1_8201_0000;
const STENCIL: u64 = 0x1_8301_0000;
const CLAMP: u32 = 0x3ac4_9ba6;

/// A depth-tested draw over a drawn surface, with this mode and these bias registers.
fn biased(mode: u32, registers: &[u32]) -> Result<Option<[u32; 3]>, String> {
    let surface = depth(DEPTH, STENCIL, SIZE, 0);
    let state = [
        surface,
        context(0x200, &[0x0070_0777]),
        context(0x205, &[mode]),
        context(0x2de, registers),
    ];
    let layout = Layout {
        width: SIZE.0,
        height: SIZE.1,
        swizzle: DEPTH_BLOCKS,
        format: Format::Depth(3),
        htile: 0,
        stencil: STENCIL,
        levels: 1,
        level: 0,
    };
    let mut rendered = Rendered::default();
    rendered.add(Target {
        address: DEPTH,
        layout,
    });
    let packets = and(colored(), state.concat());
    let made = build_over(&packets, &rendered, (true, true))?;
    Ok(made.expect("pixels").request.raster.depth_bias)
}

#[test]
fn a_draw_with_an_offset_on_both_faces_gets_the_device_bias() {
    let (scale, offset) = (32.0f32.to_bits(), (-3.0f32).to_bits());
    let both = [0x1e9, CLAMP, scale, offset, scale, offset];
    let found = biased(0x1800, &both).expect("built").expect("a bias");
    assert_eq!(
        found[0],
        (-3.0f32).to_bits(),
        "the constant factor, as it is"
    );
    assert_eq!(found[1], CLAMP, "the clamp, as it is");
    assert_eq!(
        found[2],
        2.0f32.to_bits(),
        "the slope factor, the scale over 16"
    );
    // Neither enable bit: no bias, whatever the registers hold.
    assert_eq!(biased(0, &both), Ok(None));
}

#[test]
fn a_bias_the_device_cannot_take_is_refused_by_name() {
    let (scale, offset) = (32.0f32.to_bits(), (-3.0f32).to_bits());
    let other = (1.0f32).to_bits();
    let faces = biased(0x1800, &[0x1e9, CLAMP, scale, offset, other, offset]);
    assert!(faces.expect_err("two faces").contains("two faces"));
    let one = biased(0x800, &[0x1e9, CLAMP, scale, offset, scale, offset]);
    assert!(
        one.expect_err("one face").contains("two faces"),
        "an offset on one drawn face"
    );
    let units = biased(0x1800, &[0x1e8, CLAMP, scale, offset, scale, offset]);
    let units = units.expect_err("another unit");
    assert!(
        units.contains("0x2de") && units.contains("0x1e8"),
        "{units}"
    );
    let infinite = f32::INFINITY.to_bits();
    let both = [0x1e9, CLAMP, scale, infinite, scale, infinite];
    assert!(
        biased(0x1800, &both)
            .expect_err("not finite")
            .contains("finite")
    );
}
