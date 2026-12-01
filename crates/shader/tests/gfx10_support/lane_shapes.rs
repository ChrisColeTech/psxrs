//! Control flow around `v_readfirstlane_b32`, for a whole wave. `llvm-mc -mcpu=gfx1013`
//! assembled each shape, with its branches. A shape starts with v0 as the lane's number, s0
//! as the value the lanes share, and s1 to s3 as masks of lanes. Its result is in v9 in every
//! lane at the end.

/// v1, v2 and v3 = this lane's bit of s1, s2 and s3 (lanes 32 to 63 have the same bits as 0
/// to 31); v4 = v0, v9 = 7 and s8 = s1.
pub const PROLOGUE: [u32; 9] = [
    0xd548_0001,
    0x0206_0001,
    0xd548_0002,
    0x0206_0002,
    0xd548_0003,
    0x0206_0003,
    0x7e08_0300,
    0x7e12_0287,
    0xbe88_0301,
];

pub struct Shape {
    pub name: &'static str,
    pub words: &'static [u32],
    /// Whether the translator takes it. The others may read a lane whose value differs.
    pub accepted: bool,
}

const fn accepted(name: &'static str, words: &'static [u32]) -> Shape {
    let accepted = true;
    Shape {
        name,
        words,
        accepted,
    }
}

const fn refused(name: &'static str, words: &'static [u32]) -> Shape {
    let accepted = false;
    Shape {
        name,
        words,
        accepted,
    }
}

const READ_V4: u32 = 0x7e12_0504; // v_readfirstlane_b32 s9, v4
const TAKE_S9: u32 = 0x7e12_0209; // v_mov_b32 v9, s9
const V4_SHARED: u32 = 0x7e08_0200; // v_mov_b32 v4, s0
const ALL_ON: u32 = 0xbefe_04c1; // s_mov_b64 exec, -1
const CMPX_FIRST: u32 = 0x7da4_0281; // v_cmpx_eq_u32 1, v1
const VCC_FIRST: u32 = 0x7d84_0281; // v_cmp_eq_u32 vcc, 1, v1
const VCC_SECOND: u32 = 0x7d84_0481; // v_cmp_eq_u32 vcc, 1, v2
const SAVE: u32 = 0xbe8a_246a; // s_and_saveexec_b64 s[10:11], vcc
const RESTORE: u32 = 0xbefe_040a; // s_mov_b64 exec, s[10:11]
/// `s_cbranch_execz` over this many dwords.
const fn skip(dwords: u32) -> u32 {
    0xbf88_0000 | dwords
}

pub const SHAPES: [Shape; 13] = [
    refused(
        "a lane that skipped the block is on again",
        &[
            CMPX_FIRST,
            skip(4),
            V4_SHARED,
            ALL_ON,
            READ_V4,
            TAKE_S9,
            ALL_ON,
        ],
    ),
    accepted(
        // s8 = s0, then v4 = s8 and v4 = s8 + v4.
        "only lanes that ran the block are on, as in cs_set_uint_c",
        &[
            CMPX_FIRST,
            skip(5),
            0xbe88_0300,
            0x7e08_0208,
            0x4a08_0808,
            READ_V4,
            TAKE_S9,
            ALL_ON,
        ],
    ),
    refused(
        "no lane may be on",
        &[CMPX_FIRST, V4_SHARED, READ_V4, ALL_ON, TAKE_S9],
    ),
    refused(
        "after the block, where the branch that skips it also arrives",
        &[CMPX_FIRST, skip(1), V4_SHARED, READ_V4, ALL_ON, TAKE_S9],
    ),
    refused(
        "two masks that may share no lane",
        &[
            CMPX_FIRST,
            skip(6),
            V4_SHARED,
            VCC_SECOND,
            SAVE,
            READ_V4,
            RESTORE,
            TAKE_S9,
            ALL_ON,
        ],
    ),
    accepted(
        // v5 = s0 in the outer block and is read in the inner one, whose mask is s[12:13].
        "nested branches",
        &[
            VCC_FIRST,
            SAVE,
            skip(7),
            0x7e0a_0200,
            VCC_SECOND,
            0xbe8c_246a,
            skip(2),
            0x7e12_0505,
            TAKE_S9,
            0xbefe_040c,
            RESTORE,
        ],
    ),
    refused(
        "EXEC from a saved mask, after the block",
        &[
            VCC_FIRST,
            SAVE,
            skip(1),
            V4_SHARED,
            RESTORE,
            READ_V4,
            TAKE_S9,
        ],
    ),
    accepted(
        // The block sets v9 = 5. After it, v9 = s9 + v9.
        "a value from before a branch, read after it",
        &[
            V4_SHARED,
            VCC_FIRST,
            SAVE,
            skip(1),
            0x7e12_0285,
            RESTORE,
            READ_V4,
            0x4a12_1209,
        ],
    ),
    refused(
        // s_andn2_b64 exec, s[10:11], exec: the lanes that didn't make the write.
        "an inverted mask and a value from the other lanes",
        &[
            VCC_FIRST,
            SAVE,
            V4_SHARED,
            0x8afe_7e0a,
            skip(2),
            READ_V4,
            TAKE_S9,
            ALL_ON,
        ],
    ),
    accepted(
        // s_andn2_b64 exec, exec, vcc.
        "an inverted mask and a value from its own lanes",
        &[
            VCC_FIRST,
            0x8afe_6a7e,
            skip(3),
            V4_SHARED,
            READ_V4,
            TAKE_S9,
            ALL_ON,
        ],
    ),
    refused(
        // v5 = v1; while v5 < 4: v9 = the first lane's v5, v5 += 1. A lane that starts at 1
        // leaves a round before one that starts at 0.
        "a loop's own count",
        &[
            0x7e0a_0301,
            0x7da8_0a84,
            skip(4),
            0x7e12_0505,
            TAKE_S9,
            0x4a0a_0a81,
            0xbf82_fffa,
            ALL_ON,
        ],
    ),
    accepted(
        // v5 = v1 and v6 = s0; while v5 < 4: v9 += the first lane's v6, v5 += 1 + v2. Lanes
        // leave after two, three or four rounds.
        "a shared value in a loop that lanes leave at different times",
        &[
            0x7e0a_0301,
            0x7e0c_0200,
            0x7da8_0a84,
            skip(5),
            0x7e12_0506,
            0x4a12_1209,
            0x4a0a_0a81,
            0x4a0a_0b02,
            0xbf82_fff9,
            ALL_ON,
        ],
    ),
    refused(
        // s_cbranch_vccz tests only v2's mask, with every lane on.
        "a branch on VCC, which says nothing about EXEC",
        &[
            VCC_FIRST,
            SAVE,
            V4_SHARED,
            VCC_SECOND,
            RESTORE,
            VCC_SECOND,
            0xbf86_0002,
            READ_V4,
            TAKE_S9,
            ALL_ON,
        ],
    ),
];
