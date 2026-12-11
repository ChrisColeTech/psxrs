//! `s_cbranch_vccz` where the lanes may disagree (`vccz_program.rs`, shaped like GTA VI's first
//! dispatch, 373d02fd): the console runs the block in every lane once one lane of the wave has
//! its VCC bit set. The translation votes over the wave (`kept_words/vcc_branches.rs`): its IR,
//! evaluated for the 64 threads of a group as the device runs it (`group_ir.rs`), stores what
//! the 64-lane interpreter does, in waves of 64 (the two halves combined) and of 32, with the
//! set lanes in one half, the other, both, all and none. The device run is `gpu gfx10_vccz`.
//! What can't vote is refused by name.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::exporting;
use gfx10_support::{group_effects, group_ir, vccz_program};
use shader::{SubgroupOp, ValueKind, compile, compile_dispatch};

fn votes(program: &shader::Program, op: SubgroupOp) -> usize {
    let values = program.values.iter();
    values
        .filter(|it| matches!(it.kind, ValueKind::Subgroup(found, _) if found == op))
        .count()
}

#[test]
fn the_rule_is_the_interpreter_s_for_a_wave_of_64() {
    for (case, compare) in vccz_program::CASES {
        let rule = vccz_program::expected(compare, 64);
        assert_eq!(vccz_program::interpreted(compare), rule, "{case}");
    }
}

#[test]
fn the_vote_s_ir_stores_what_the_console_does() {
    for wave in [32, 64] {
        for (case, compare) in vccz_program::CASES {
            let binary = vccz_program::binary(compare, wave as u32);
            let module = compile_dispatch(&binary).unwrap_or_else(|e| panic!("{case}: {e}"));
            // A VCC the same in every lane needs no vote (in waves of 32 the scalar write
            // under the branch has a vote of its own: `wave_follow.rs`).
            let uniform = matches!(case, "all" | "none");
            if wave == 64 {
                let voted = votes(module.program(), SubgroupOp::AnyInWave);
                assert_eq!(voted == 0, uniform, "{case}");
            }
            let stored = group_ir::stores(module.program(), 64, &[0; 4]);
            let expected = vccz_program::expected(compare, wave);
            for (thread, want) in expected.iter().enumerate() {
                let place = 48 * thread as u32;
                let got = [stored[thread][&place], stored[thread][&(place + 4)]];
                assert_eq!(got, *want, "{case}, waves of {wave}, thread {thread}");
            }
            assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
        }
    }
}

#[test]
fn lanes_that_are_off_count_with_their_own_bit() {
    for (scc_set, narrow) in [(false, false), (true, false), (false, true), (true, true)] {
        let case = format!("SCC {scc_set}, EXEC narrowed {narrow}");
        let (binary, expected) = vccz_program::orn2(scc_set, narrow);
        let module = compile_dispatch(&binary).unwrap_or_else(|e| panic!("{case}: {e}"));
        let stored = group_ir::stores(module.program(), 64, &[0; 4]);
        for (thread, want) in expected.iter().enumerate() {
            let place = 48 * thread as u32;
            let got = [stored[thread][&place], stored[thread][&(place + 4)]];
            assert_eq!(got, *want, "{case}, thread {thread}");
        }
        assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    }
}

/// A pixel program: `v_cmp_gt_u32 vcc, 5, v0`, `s_cbranch_vccz` past `s_mov_b32 s5, 9`;
/// s5 = 3 before; v0 = s5 exported.
const PIXEL: [u32; 6] = [
    0xbe85_0383,
    0x7d88_0085,
    0xbf86_0001,
    0xbe85_0389,
    0x7e00_0205,
    0xbf80_0000,
];
/// `v_mov_b32 v1, s0`, then `v_mov_b32_dpp v0, v1 quad_perm:[1,0,3,2] bound_ctrl:1`.
const QUAD_READ: [u32; 3] = [0x7e02_0200, 0x7e00_02fa, 0xff08_b101];

#[test]
fn a_pixel_program_votes_over_its_subgroup_unless_it_reads_other_lanes() {
    let compiled = compile(&exporting(&PIXEL)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(votes(&compiled.ir, SubgroupOp::Any), 1);
    assert!(support::spirv_val(&compiled.spirv), "spirv-val");
    let words = [&QUAD_READ[..], &PIXEL].concat();
    let error = compile(&exporting(&words))
        .expect_err("refused")
        .to_string();
    assert!(error.contains("reads other lanes"), "{error}");
}

/// s5 = 3; s[10:11] = EXEC; v1 = v4 = 0; s6 = 0; LOOP: `v_cmpx_lt_u32 s6, v0` (lanes leave),
/// out when EXEC is empty; v1 += 1; `v_cmp_gt_u32 vcc, 5, v0`, `s_cbranch_vccz` past
/// `s_mov_b32 s5, 9`; v4 += s5; s6 += 1; `s_branch` back (the loop's only way out is the empty
/// EXEC); EXEC back; each thread stores v1 (the turns it stayed: `v0`) and v4 at `16 v0`. A wave
/// of 64's vote in a loop whose threads leave at different turns.
const IN_A_LOOP: [u32; 21] = [
    0xbe85_0383,
    0xbe8a_047e,
    0x7e02_0280,
    0x7e08_0280,
    0xbe86_0380,
    0x7da2_0006,
    0xbf88_0007,
    0x4a02_0281,
    0x7d88_0085,
    0xbf86_0001,
    0xbe85_0389,
    0x4a08_0805,
    0x8006_8106,
    0xbf82_fff7,
    0xbefe_040a,
    0x3422_0084,
    0xe070_1000,
    0x8000_0111,
    0xe070_1004,
    0x8000_0411,
    0xbf81_0000,
];

#[test]
fn a_vote_in_a_loop_the_threads_leave_unevenly_turns_until_none_wants_another() {
    // In a loop that may turn more often in some threads, a vote across the wave of 64 needs
    // every thread at its barriers: the loop turns until no thread of the group wants another
    // turn (`translate/carry.rs`, `group_again`). Each thread's stores are the 64-lane
    // interpreter's (the ISA's definition), the IR evaluated for the 64 threads.
    let mut binary = vccz_program::binary(0, 64);
    binary.code = IN_A_LOOP.iter().flat_map(|w| w.to_le_bytes()).collect();
    let module = compile_dispatch(&binary).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    assert_eq!(votes(module.program(), SubgroupOp::AnyInGroup), 1);
    assert_eq!(votes(module.program(), SubgroupOp::AnyInWave), 1);
    let recorded = &module.program().loops;
    assert!(recorded.iter().all(|it| matches!(
        module.program().values[it.again.0 as usize].kind,
        ValueKind::Subgroup(SubgroupOp::AnyInGroup, _)
    )));
    // By the ISA (the interpreter has no `v_cmpx`): EXEC only narrows, so lane `t` stays in
    // `t` turns; in each of the first 4 turns some lane below 5 is still in, so the vote lets
    // the wave write s5 = 9, which it keeps, and every lane that is in adds it.
    let user = [0x10_0000, 0, 0x1000, 3 << 28];
    let found = group_effects::evaluate(module.program(), (64, &user, 64), 0);
    for thread in 0..64u32 {
        let stayed = thread;
        let place = 16 * thread;
        let own = &found.stores[thread as usize];
        assert_eq!(own.get(&place), Some(&stayed), "thread {thread}: {own:?}");
        assert_eq!(
            own.get(&(place + 4)),
            Some(&(9 * stayed)),
            "thread {thread}"
        );
    }
    // With a way out besides the empty EXEC (a counted back branch) a thread that is done
    // would leave by the edge of the last turn, which is not its own: each exit latches
    // (`translate/iterate/latch.rs`; the stores after such a loop are `gfx10_loop_exits`).
    let two_exits = [
        0xbe86_0380u32,
        0x7da2_0006,
        0xbf88_0006,
        0x7d88_0085,
        0xbf86_0001,
        0xbe85_0389,
        0x8006_8106,
        0xbf0a_8406,
        0xbf85_fff8,
        0xbf81_0000,
    ];
    let mut binary = vccz_program::binary(0, 64);
    binary.code = two_exits.iter().flat_map(|w| w.to_le_bytes()).collect();
    let module = compile_dispatch(&binary).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    let latches = module.program().loops.iter().map(|it| it.carried.len());
    assert!(
        latches.max().is_some_and(|most| most >= 3),
        "the exits latch"
    );
    let compare = vccz_program::CASES[0].1;
    // A group of 32 threads: half a wave of 64.
    let mut binary = vccz_program::binary(compare, 64);
    binary.registers.workgroup_size = [32, 1, 1];
    let error = compile_dispatch(&binary).expect_err("refused").to_string();
    assert!(error.contains("no vote over the wave"), "{error}");
    // A dispatch that may end inside a group: a thread past it would miss the barrier.
    let mut binary = vccz_program::binary(compare, 64);
    if let Some(entry) = binary.registers.dispatch.as_mut() {
        entry.ends_inside_group = true;
    }
    let error = compile_dispatch(&binary).expect_err("refused").to_string();
    assert!(error.contains("no vote over the wave"), "{error}");
}
