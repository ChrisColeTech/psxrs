//! `v_writelane_b32` and `v_readlane_b32` (`translate/gfx10/lane_slots.rs`): scalar values
//! kept in a VGPR's lanes and read back, and a lane of a value that is the same in every
//! lane, against the 64-lane interpreter for every lane; and what is refused.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::compare::Program;
use gfx10_support::evaluator;
use gfx10_support::pixel::{S_ENDPGM, pixel};
use gfx10_support::wave::{LANES, Wave};
use gfx10_support::world::World;
use shader::gfx10::WaveSize;
use shader::{compile, disassemble_gfx10};

/// v_cvt_u32_f32 v0, v2: the lane's number, from the pixel's x.
const LANE: u32 = 0x7e00_0f02;
/// exp mrt0, v9, off, off, off done vm
const EXPORT_V9: [u32; 2] = [0xf800_1801, 0x0000_0009];
const USER_WORDS: usize = 4;

/// s5 and user word 0 kept in lanes 7 and 2 of v3 and read back; lane 63 of v4, which holds
/// user word 1 in every lane; v9 is their sum.
const SPILLS: [u32; 22] = [
    0xbe85_03ff, // s_mov_b32 s5, 0x1234
    0x0000_1234,
    0xd761_0003, // v_writelane_b32 v3, s5, 7
    0x0201_0e05,
    0xbe85_0380, // s_mov_b32 s5, 0
    0xd761_0003, // v_writelane_b32 v3, s0, 2
    0x0201_0400,
    0xd760_0006, // v_readlane_b32 s6, v3, 7
    0x0201_0f03,
    0xd760_0007, // v_readlane_b32 s7, v3, 2
    0x0201_0503,
    0x7e08_0201, // v_mov_b32 v4, s1
    0xd760_0008, // v_readlane_b32 s8, v4, 63
    0x0201_7f04,
    0x7e12_0206, // v_mov_b32 v9, s6
    0x4a12_1207, // v_add_nc_u32 v9, s7, v9
    0x4a12_1208, // v_add_nc_u32 v9, s8, v9
    0xbf80_0000, // s_nop
    0xbf80_0000,
    0xbf80_0000,
    0xbf80_0000,
    0xbf80_0000,
];

fn interpreted(body: &[u32], input: &[u32]) -> [u32; LANES] {
    let code: Vec<u8> = body.iter().flat_map(|word| word.to_le_bytes()).collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(input);
    wave.run(&decoded);
    wave.register(9)
}

fn translated(body: &[u32]) -> shader::ShaderBinary {
    pixel(
        &[&[LANE], body, &EXPORT_V9, &[S_ENDPGM]].concat(),
        USER_WORDS,
    )
}

#[test]
fn kept_lanes_and_a_lane_of_a_shared_value_read_back_in_every_lane() {
    let program = Program::new(translated(&SPILLS));
    let mut world = World::new(0, USER_WORDS);
    for input in [[0, 0, 0, 0], [5, 0x7000_0000, 9, 9], [u32::MAX, 3, 0, 1]] {
        world.user_data = input.to_vec();
        let expected = interpreted(&SPILLS, &input);
        assert_eq!(
            expected[0],
            0x1234_u32.wrapping_add(input[0]).wrapping_add(input[1])
        );
        for (lane, expected) in expected.into_iter().enumerate() {
            world.position[0] = lane as f32 + 0.5;
            let found = evaluator::run(&program.compiled.ir, &world).exports[0].1[0];
            assert_eq!(found, Some(expected), "{input:08x?}, lane {lane}");
        }
    }
}

fn refusal(body: &[u32]) -> String {
    let error = compile(&translated(&[&SPILLS[..17], body].concat()));
    error.expect_err("refused").to_string()
}

#[test]
fn what_one_lane_cannot_know_is_refused() {
    // v_readlane_b32 s9, v0, 5: the lane's own number differs between lanes.
    let error = refusal(&[0xd760_0009, 0x0201_0b00]);
    assert!(
        error.contains("lane 5 of a value that may differ"),
        "{error}"
    );
    // v_mov_b32 v9, v3: the lanes v_writelane_b32 left aren't this lane's.
    let error = refusal(&[0x7e12_0303]);
    assert!(error.contains("nothing has written"), "{error}");
    // v_cmp_eq_u32 vcc, 3, v0; s_and_saveexec_b64 s[10:11], vcc; s_cbranch_execz 2;
    // v_writelane_b32 v3, s5, 1; s_or_b64 exec, exec, s[10:11]
    let branch = [
        0x7d84_0083,
        0xbe8a_246a,
        0xbf88_0002,
        0xd761_0003,
        0x0201_0205,
        0x88fe_0a7e,
    ];
    let error = refusal(&branch);
    assert!(error.contains("may not run it once"), "{error}");
}
