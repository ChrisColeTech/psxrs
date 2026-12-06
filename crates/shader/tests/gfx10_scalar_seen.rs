//! gfx10 scalar registers read where the lane passed through their last write: a lane in a
//! block sees what the block wrote (`Translator::scalar_seen`), not the value from before it,
//! which is for lanes that never get there. GTA VI's pixel programs (`shaders.rpf@3265520`
//! and some 1,000 more) put the wave's quads into an `_a` sample's S# with `s_or_b32`, whose
//! SCC (which no lane can compute) is kept by lanes the alpha test removes, and read the SCC
//! a later block writes. `llvm-mc -mcpu=gfx1013` (wave64) assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::exporting;
use shader::compile;

/// The shape: `s_mov_b64 s[24:25], exec`; `s_wqm_b64 exec, exec`; `s_cmp_lg_u32 0, s0`;
/// `s_cbranch_scc1` to the merge; `v_cmp_eq_u32 vcc, 1, v2`; `s_mov_b64 s[28:29], vcc`;
/// `s_quadmask_b64 vcc, s[28:29]`; `s_lshl_b32 vcc_lo, vcc_lo, 12`; `s_or_b32 s3, s3,
/// vcc_lo` (SCC: the quads); `s_mov_b64 vcc, exec`; `v_cmpx_ne_u32 0, v3`; `s_cbranch_execz`
/// past the kill; `s_andn2_b64 s[24:25], s[24:25], exec`; `s_cbranch_scc0` to the end;
/// `s_mov_b64 exec, vcc`; the merge: `s_bitcmp1_b32 s1, 0`; `v_mov_b32 v0, src_scc`.
const SHAPE: [u32; 17] = [
    0xbe98_047e,
    0xbefe_0a7e,
    0xbf07_0080,
    0xbf85_000b,
    0x7d84_0481,
    0xbe9c_046a,
    0xbeea_2d1c,
    0x8f6a_8c6a,
    0x8803_6a03,
    0xbeea_047e,
    0x7daa_0680,
    0xbf88_0002,
    0x8a98_7e18,
    0xbf84_0003,
    0xbefe_046a,
    0xbf0d_8001,
    0x7e00_02fd,
];

/// Before the rule the module read the older SCC for lanes that never reach the read, and
/// the quads with it: "s_quadmask of a lane mask is used". The `s_cbranch_scc0` after the
/// kill also needs `predicate_selects.rs`: its "on and SCC clear" holds only for lanes that
/// ran `s_andn2`, so the quads' SCC (kept by the others) counts for none; without that rule
/// this module is refused too.
#[test]
fn an_scc_written_in_the_readers_block_hides_the_quads_before_it() {
    let compiled = compile(&exporting(&SHAPE)).expect("the quads are not read");
    assert!(
        support::spirv_val(&compiled.spirv),
        "spirv-val is installed and passes"
    );
}
