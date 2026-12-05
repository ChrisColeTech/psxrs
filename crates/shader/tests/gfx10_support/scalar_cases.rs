//! Lane masks in waves of 32: short sequences that take their inputs from s0-s2 (also in
//! v0-v2) and leave the result in v3, as in `operations.rs`. `llvm-mc -mcpu=gfx1013
//! -mattr=+wavefrontsize32` assembled the words. The wave-64 forms are in `more_cases.rs`.

/// v3 = 1.0, v3 = 0: written only while the lane is on.
const ONE: u32 = 0x7e06_02f2;
const ZERO: u32 = 0x7e06_0280;
/// vcc_lo = v0 < v1; exec_lo = all lanes; v3 = vcc_lo ? v0 : v2.
const COMPARE: u32 = 0x7c02_0300;
const ALL: u32 = 0xbefe_03c1;
const PICK: u32 = 0x0206_0102;
/// s8 = v0 <= v2 (SDWA, whole dwords).
pub const SECOND: [u32; 2] = [0x7d86_04f9, 0x0606_8800];
/// exec_lo = v0 > v2, so that both of an EXEC form's inputs vary.
const EXEC_FIRST: u32 = 0x7da8_0500;

/// Each EXEC form with vcc_lo as its source: whether the lane is on after it.
pub const EXEC: [(&str, u32); 12] = [
    ("s_and_saveexec_b32", 0xbe86_3c6a),
    ("s_or_saveexec_b32", 0xbe86_3d6a),
    ("s_xor_saveexec_b32", 0xbe86_3e6a),
    ("s_andn2_saveexec_b32", 0xbe86_3f6a),
    ("s_orn2_saveexec_b32", 0xbe86_406a),
    ("s_nand_saveexec_b32", 0xbe86_416a),
    ("s_nor_saveexec_b32", 0xbe86_426a),
    ("s_xnor_saveexec_b32", 0xbe86_436a),
    ("s_andn1_saveexec_b32", 0xbe86_446a),
    ("s_orn1_saveexec_b32", 0xbe86_456a),
    ("s_andn1_wrexec_b32", 0xbe86_466a),
    ("s_andn2_wrexec_b32", 0xbe86_476a),
];

/// `op vcc_lo, s8, vcc_lo` on two masks.
pub const LOGIC: [(&str, u32); 11] = [
    ("s_and_b32", 0x876a_6a08),
    ("s_or_b32", 0x886a_6a08),
    ("s_xor_b32", 0x896a_6a08),
    ("s_andn2_b32", 0x8a6a_6a08),
    ("s_orn2_b32", 0x8b6a_6a08),
    ("s_nand_b32", 0x8c6a_6a08),
    ("s_nor_b32", 0x8d6a_6a08),
    ("s_xnor_b32", 0x8e6a_6a08),
    ("s_not_b32 vcc_lo, s8", 0xbeea_0708),
    ("s_mov_b32 vcc_lo, s8", 0xbeea_0308),
    ("s_cselect_b32 vcc_lo, s8, vcc_lo", 0x856a_6a08),
];

pub fn exec_case(op: u32) -> Vec<u32> {
    vec![COMPARE, EXEC_FIRST, ZERO, op, ONE, ALL]
}

/// SCC = s0 < s1, s8 = v0 <= v2, vcc_lo = v0 < v1, the operation, a pick by vcc_lo.
pub fn logic_case(op: u32) -> Vec<u32> {
    [&[0xbf0a_0100], &SECOND[..], &[COMPARE, op, PICK]].concat()
}
