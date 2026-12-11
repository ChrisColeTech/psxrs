//! Programs for the lane path's unit tests (docs/waves/W1c.md), bytes as `llvm-mc
//! -arch=amdgcn -mcpu=bonaire` encodes them. Shared by `shader`'s `lane_path.rs` and `gpu`'s
//! device test. The output V# is in user SGPRs 0-3.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// The program of `words` with its entry state from `resources` and a group of `group`, as a
/// GNM dispatch gives the lane path one (`renderer/compute.rs`).
pub fn binary(words: &[u32], user: Vec<u32>, resources: u32, group: [u32; 3]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = group;
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx7, resources).expect("entry"));
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// `COMPUTE_PGM_RSRC2`: eight user SGPRs, the thread's x number in v0.
pub const RESOURCES: u32 = 8 << 1;
/// Two waves of 64: the cross-lane reads meet in each wave's own two subgroups.
pub const CROSS_GROUP: [u32; 3] = [128, 1, 1];

/// The wave's cross-lane reads the checked translation has rules for, on subgroups: under a
/// divergent `EXEC` (lanes with `v0 >= 37` take `v1 = v0 + 100`) `v_readfirstlane_b32 s6,
/// v1`, which those lanes keep in v2 (0 elsewhere); with the whole wave again, a vote: `v3` is
/// 1 when any lane of the wave has `v0 < 40` (`s_cbranch_vccz` on the compare's mask). Each
/// lane stores v2, v3 at byte `8 * v0`.
pub const CROSS_LANE: [u32; 16] = [
    0x7e04_0280, // v_mov_b32 v2, 0
    0x7d86_00a5, // v_cmp_le_u32 vcc, 37, v0
    0xbe84_246a, // s_and_saveexec_b64 s[4:5], vcc
    0x4a02_00ff, // v_add_i32 v1, vcc, 0x64, v0
    0x0000_0064,
    0x7e0c_0501, // v_readfirstlane_b32 s6, v1
    0x7e04_0206, // v_mov_b32 v2, s6
    0x88fe_047e, // s_or_b64 exec, exec, s[4:5]
    0x7e06_0280, // v_mov_b32 v3, 0
    0x7d88_00a8, // v_cmp_gt_u32 vcc, 40, v0
    0xbf86_0001, // s_cbranch_vccz skip
    0x7e06_0281, // v_mov_b32 v3, 1
    0x340c_0083, // skip: v_lshlrev_b32 v6, 3, v0
    0xe074_1000, // buffer_store_dwordx2 v[2:3], v6, s[0:3], 0 offen
    0x8000_0206,
    0xbf81_0000, // s_endpgm
];

/// What thread `x` of the group stores, as GCN runs it: each wave of 64 reads its own lanes.
pub fn cross_lane_expected(x: u32) -> [u32; 2] {
    let wave = x / 64 * 64;
    let first = (wave..wave + 64)
        .find(|it| *it >= 37)
        .expect("an active lane");
    let any = (wave..wave + 64).any(|it| it < 40);
    let kept = if x >= 37 { first + 100 } else { 0 };
    [kept, u32::from(any)]
}

/// Lanes 0-3 add 1 at byte 4 of the V# in s[0:3], `glc` returning each lane's old word into
/// v16, then add that at byte 0.
pub const ATOMIC_ADD: [u32; 8] = [
    0x7e20_0281, // v_mov_b32 v16, 1
    0x7d88_0084, // v_cmp_gt_u32 vcc, 4, v0
    0xbe84_246a, // s_and_saveexec_b64 s[4:5], vcc
    0xe0c8_4004, // buffer_atomic_add v16, off, s[0:3], 0 offset:4 glc
    0x8000_1000,
    0xe0c8_0000, // buffer_atomic_add v16, off, s[0:3], 0
    0x8000_1000,
    0xbf81_0000, // s_endpgm
];

/// Fourteen user SGPRs and the group's x number after them (`COMPUTE_PGM_RSRC2` of the First
/// Light programs that read their V#s from a table).
pub const TABLE_RESOURCES: u32 = 0x9c;

/// The V# at dword 0 of the table s[12:13] points at; `s_buffer_load_dword` of its dword 4,
/// which every lane stores at byte `4 * v0` through the V# in s[0:3].
pub const TABLE_LOAD: [u32; 11] = [
    0xc088_0d00, // s_load_dwordx4 s[16:19], s[12:13], 0x0
    0x936a_c00e, // s_mul_i32 vcc_lo, s14, 64
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xc207_1104, // s_buffer_load_dword s14, s[16:19], 0x4
    0x4a04_006a, // v_add_i32 v2, vcc, vcc_lo, v0
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0x7e02_020e, // v_mov_b32 v1, s14
    0x3406_0082, // v_lshlrev_b32 v3, 2, v0
    0xe070_1000, // buffer_store_dword v1, v3, s[0:3], 0 offen
    0x8000_0103,
    0xbf81_0000, // s_endpgm
];

/// Each lane loads the dword at byte `4 * v0` through the V# in s[4:7], adds `v0`, and stores
/// it at the same byte through the V# in s[0:3].
pub const LOAD_ADD: [u32; 8] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0xe030_1000, // buffer_load_dword v2, v1, s[4:7], 0 offen
    0x8001_0201,
    0xbf8c_0f70, // s_waitcnt vmcnt(0)
    0x4a04_0102, // v_add_i32 v2, vcc, v2, v0
    0xe070_1000, // buffer_store_dword v2, v1, s[0:3], 0 offen
    0x8000_0201,
    0xbf81_0000, // s_endpgm
];
