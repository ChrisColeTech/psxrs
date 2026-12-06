//! `v_readlane_b32` of a lane `v_writelane_b32` kept, where no lane bit shows the reading lane
//! was on at the write (a loop's carried predicate), but every path to the read runs the write
//! and the word is the same in every lane: the wave ran it (GTA VI's vertex programs, e.g.
//! `shaders.rpf@1b476e`). The IR evaluated (`evaluator.rs`; the interpreter has no lanes to
//! write); a write a path skips is refused. `llvm-mc -mcpu=gfx1013 -mattr=+wavefrontsize64`
//! assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::evaluator;
use gfx10_support::pixel::exporting;
use gfx10_support::world::World;
use shader::compile;

/// Lanes where s2 < s3 write lane 3 with s0, read it back twice in a loop and add both to s1.
const IN_A_LOOP: [u32; 15] = [
    0x7e04_0202, // v_mov_b32 v2, s2
    0x7e06_0203, // v_mov_b32 v3, s3
    0x7da2_0702, // v_cmpx_lt_u32 v2, v3
    0xbf88_000a, // s_cbranch_execz END
    0xd761_0005, // v_writelane_b32 v5, s0, 3
    0x0201_0600,
    0xbe84_0382, // s_mov_b32 s4, 2
    0xd760_0006, // LOOP: v_readlane_b32 s6, v5, 3
    0x0201_0705,
    0x8001_0601, // s_add_u32 s1, s1, s6
    0x8084_8104, // s_sub_u32 s4, s4, 1
    0xbf07_8004, // s_cmp_lg_u32 s4, 0
    0xbf85_fffa, // s_cbranch_scc1 LOOP
    0x7e00_0201, // v_mov_b32 v0, s1
    0xbefe_04c1, // END: s_mov_b64 exec, -1
];

#[test]
fn a_lane_written_before_a_loop_is_read_inside_it() {
    let compiled = compile(&exporting(&IN_A_LOOP)).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let mut checked = 0;
    for seed in 0..256 {
        let world = World::new(seed, 16);
        let user = &world.user_data;
        if user[2] >= user[3] {
            continue;
        }
        let evaluation = evaluator::run(&compiled.ir, &world);
        let expected = user[1].wrapping_add(user[0].wrapping_mul(2));
        assert_eq!(evaluation.exports[0].1[0], Some(expected), "seed {seed}");
        checked += 1;
    }
    assert!(checked > 16, "{checked} worlds wrote the lane");
}

#[test]
fn a_lane_written_on_a_path_the_read_may_skip_is_refused() {
    // s_cmp_eq_u32 s0, s1; s_cbranch_scc1 past the write.
    let mut words = IN_A_LOOP.to_vec();
    words[3] = 0xbf88_000c;
    words.splice(4..4, [0xbf06_0100, 0xbf85_0002]);
    let error = compile(&exporting(&words))
        .expect_err("refused")
        .to_string();
    assert!(
        error.contains("written in a block this read may run without"),
        "{error}"
    );
}
