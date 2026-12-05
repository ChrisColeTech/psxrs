//! 16-bit interpolation (`translate/gfx10/half_interpolation.rs`): both forms against the
//! interpreter, both halves of a channel and of the result, and the module's per-vertex
//! reads validate. `llvm-mc -mcpu=gfx1013` assembled the words unless a comment says
//! otherwise. The device run is `gpu gfx10_half_interpolation`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel;
use shader::compile;

/// Both halves of `attr3.x`/`attr3.y` into the two halves of v2, then `v_mov_b32 v0, v2`.
const BOTH_HALVES: [u32; 9] = [
    0xd742_0002, // v_interp_p1ll_f16 v2, v0, attr3.x
    0x0202_0003,
    0xd75a_0002, // v_interp_p2_f16 v2, v1, attr3.x, v2
    0x040a_0203,
    0xd742_0003, // v_interp_p1ll_f16 v3, v0, attr3.y high
    0x0202_0143,
    // Not from llvm-mc (it takes no op_sel here): v_interp_p2_f16 v2, v1, attr3.y, v3 high
    // with op_sel bit 3, the result's high half
    0xd75a_4002,
    0x040e_0343,
    0x7e00_0302, // v_mov_b32 v0, v2
];

/// `v_interp_p1ll_f16 v4, v0, attr5.w`, then `v_mov_b32 v0, v4`: the 32-bit half-way value.
const HALF_WAY: [u32; 3] = [0xd742_0004, 0x0202_00c5, 0x7e00_0304];

#[test]
fn both_forms_give_the_interpreters_answers() {
    pixel::agree(&BOTH_HALVES);
    pixel::agree(&HALF_WAY);
}

#[test]
fn the_module_reads_each_vertex_and_validates() {
    let compiled = compile(&pixel::exporting(&BOTH_HALVES));
    let compiled = compiled.unwrap_or_else(|error| panic!("{error}"));
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("{message}");
    }
}
