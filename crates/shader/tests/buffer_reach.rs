//! A lane load of a constant dword (`DispatchModule::constant_reach`): its binding's reach is
//! the dword after it, and compiled for a binding known to hold that many dwords
//! (`ShaderRegisters::buffer_dwords`) the load is unguarded; known to hold fewer, it keeps its
//! bound. Both modules validate.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::compile_lane;
use support::lane_programs::{RESOURCES, binary};
use support::wave_programs::buffer;

const AT: u64 = 0x1000_0000;

/// Each thread loads dword 2 of the V# in s[0:3] and stores it at byte `4 * v0` of the one in
/// s[4:7] (`llvm-mc -arch=amdgcn -mcpu=bonaire`).
const CONSTANT_LOAD: [u32; 7] = [
    0xe030_0008, // buffer_load_dword v1, off, s[0:3], 0 offset:8
    0x8000_0100,
    0xbf8c_0f70, // s_waitcnt vmcnt(0)
    0x3404_0082, // v_lshlrev_b32 v2, 2, v0
    0xe070_1000, // buffer_store_dword v1, v2, s[4:7], 0 offen
    0x8001_0102,
    0xbf81_0000, // s_endpgm
];

/// `OpBranchConditional`s in a module.
fn branches(words: &[u32]) -> usize {
    words
        .iter()
        .filter(|it| *it & 0xffff == 250 && *it >> 16 >= 4)
        .count()
}

#[test]
fn a_constant_load_inside_its_known_binding_loads_unguarded() {
    let mut user = buffer(AT, 0x100);
    user.extend(buffer(AT + 0x100, 0x100));
    let mut program = binary(&CONSTANT_LOAD, user, RESOURCES, [64, 1, 1]);
    let guarded = compile_lane(&program).expect("compiles");
    let reach = guarded.constant_reach();
    assert_eq!(reach.len(), 1, "{reach:?}");
    let (binding, end) = reach[0];
    assert_eq!(end, 3);
    support::spirv_val(guarded.words_to_validate());
    program.registers.buffer_dwords = vec![(binding, end)];
    let proven = compile_lane(&program).expect("compiles");
    support::spirv_val(proven.words_to_validate());
    let before = branches(guarded.words_to_validate());
    assert_eq!(
        branches(proven.words_to_validate()),
        before - 1,
        "the load's branch is gone"
    );
    program.registers.buffer_dwords = vec![(binding, end - 1)];
    let short = compile_lane(&program).expect("compiles");
    assert_eq!(
        branches(short.words_to_validate()),
        before,
        "a shorter binding keeps it"
    );
}
