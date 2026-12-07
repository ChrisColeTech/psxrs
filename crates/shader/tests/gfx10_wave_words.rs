//! Scalar words the wave may hold another value of (`translate/kept_words/wave_words.rs`): a
//! scalar written where the followed lane was off while other lanes ran the write. Read after
//! a loop the lane left by EXEC (the device stored the lane's own count of turns, not the
//! wave's), or after a block under `s_cbranch_execz`, it is refused; under an SCC branch (the
//! wave's way), or inside the writing block, it isn't. `llvm-mc -mcpu=gfx1013` assembled the
//! words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::or_program::{self, WAVE_COUNT};
use gfx10_support::shared_program::{PLACE, S_ENDPGM, store};
use shader::{ShaderBinary, compile_dispatch};

const REFUSAL: &str = "the wave's word may differ from the lane's";

/// A compute program (v0 the thread's number): v1 = 0, s5 = 3, v2 = s2, v3 = s3, s[10:11] =
/// EXEC; the test and its branch past `s_mov_b32 s5, 7`; EXEC back; v1 = s5; v1 stored.
fn branch(test: [u32; 2]) -> ShaderBinary {
    let body = [
        0x7e02_0280,
        0xbe85_0383,
        0x7e04_0202,
        0x7e06_0203,
        0xbe8a_047e,
        test[0],
        test[1],
        0xbe85_0387,
        0xbefe_040a,
        0x7e02_0205,
    ];
    program(&body)
}

fn program(body: &[u32]) -> ShaderBinary {
    let mut binary = or_program::binary(64);
    let words = body.iter().chain(&PLACE).copied().chain(store(0, 1));
    let words: Vec<u32> = words.chain([S_ENDPGM]).collect();
    binary.code = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    binary
}

/// `v_cmpx_lt_u32 v0, v3`, `s_cbranch_execz`: the lane's way, by its thread number.
const BY_EXEC: [u32; 2] = [0x7da2_0700, 0xbf88_0001];
/// `s_cmp_lt_u32 s2, s3`, `s_cbranch_scc0`: the wave's way.
const BY_SCC: [u32; 2] = [0xbf0a_0302, 0xbf84_0001];

#[test]
fn a_loop_s_count_read_after_lanes_left_by_exec_is_refused() {
    let mut binary = or_program::binary(64);
    let mut words = or_program::words();
    words.insert(or_program::BODY.len(), WAVE_COUNT);
    binary.code = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let error = compile_dispatch(&binary).expect_err("refused").to_string();
    assert!(error.contains(REFUSAL), "{error}");
    assert!(
        compile_dispatch(&or_program::binary(64)).is_ok(),
        "without the read"
    );
}

#[test]
fn a_scalar_written_where_lanes_were_off_is_refused_after_the_block() {
    let error = compile_dispatch(&branch(BY_EXEC)).expect_err("refused");
    assert!(error.to_string().contains(REFUSAL), "{error}");
}

#[test]
fn a_scalar_written_on_the_wave_s_way_is_read_after_the_block() {
    compile_dispatch(&branch(BY_SCC)).unwrap_or_else(|error| panic!("{error}"));
    // Read in the writing block itself: v1 = s5 before EXEC is put back.
    let mut inside = branch([BY_EXEC[0], 0xbf88_0002]).code;
    let (first, second) = (8 * 4, 9 * 4);
    let moved: Vec<u8> = inside[first..second].to_vec();
    inside.copy_within(second..second + 4, first);
    inside[second..second + 4].copy_from_slice(&moved);
    let mut binary = or_program::binary(64);
    binary.code = inside;
    compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
}
