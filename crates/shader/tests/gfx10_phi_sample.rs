//! A sample after a join whose T# a lane's path chose (`translate/gfx10/image/phi_leaves.rs`,
//! GTA VI's `cf980cb`): two paths, each past an `s_cbranch_execz`, load their T# from different
//! table words into the same registers, and the sample after the join runs once for each
//! path's T#, the lane keeping its own path's. The translation against the interpreter over
//! many worlds, whose lanes take either path. The words were assembled by hand from the ISA's
//! encodings.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::agree;

/// v5 = the pixel's x as an integer, `& 3`.
const FILL: [u32; 2] = [0x7e0a_0f02, 0x360a_0a83];
/// `v_cmp_lt_u32 vcc, 2, v5`; `s_mov_b64 s[44:45], exec`; `s_and_saveexec_b64 s[42:43], vcc`;
/// `s_cbranch_execz` over the load.
const IF: [u32; 4] = [0x7d82_0a82, 0xbeac_047e, 0xbeaa_246a, 0xbf88_0002];
/// `s_load_dwordx8 s[20:27], s[0:1], <bytes>`: the T# from a table.
fn load(bytes: u32) -> [u32; 2] {
    [0xf40c_0500, 0xfa00_0000 | bytes]
}
/// `s_andn2_b64 exec, s[42:43], exec`: the lanes the first path left; `s_cbranch_execz`.
const ELSE: [u32; 2] = [0x8afe_7e2a, 0xbf88_0002];
/// `s_mov_b64 exec, s[44:45]`; `s_waitcnt lgkmcnt(0)`; `image_sample v[6:9], v[2:3],
/// s[20:27], s[4:7] dmask:0xf dim:2D`; `s_waitcnt vmcnt(0)`; `v_mov_b32 v0, v6`.
const SAMPLE: [u32; 6] = [
    0xbefe_042c,
    0xbf8c_c07f,
    0xf080_0f08,
    0x0025_0602,
    0xbf8c_3f70,
    0x7e00_0306,
];

fn words(second: u32) -> Vec<u32> {
    let parts = [&FILL[..], &IF, &load(0), &ELSE, &load(second), &SAMPLE];
    parts.concat()
}

#[test]
fn a_sample_after_two_paths_loads_agrees_with_the_interpreter() {
    let program = agree(&words(0x20));
    let resources = &program.compiled.resources;
    assert_eq!(resources.images.len(), 2, "one T# for each path");
    assert!(support::spirv_val(&program.compiled.spirv), "spirv-val");
}

/// Both paths load the same words: still two leaves, agreeing.
#[test]
fn two_paths_that_load_the_same_words_still_agree() {
    agree(&words(0));
}
