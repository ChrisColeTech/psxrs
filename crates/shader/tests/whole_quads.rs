//! `s_wqm_b64` can turn a lane back on that a mask turned off, and the one lane that is
//! followed can't see that. Such a lane's registers may be read only where the lane was on
//! before. `llvm-mc` assembled the words (`-mcpu=bonaire`, and `-mcpu=gfx1013` for gfx10).
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::exporting;
use shader::{ShaderStage, compile};
use support::S_ENDPGM;

const REASON: &str = "whole-quad mode may have changed";
/// `s_mov_b32 m0, s12`, then v2 is an attribute.
const ATTRIBUTE: &[u32] = &[0xbefc_030c, 0xc808_0000, 0xc809_0001];
/// s_mov_b64 s[20:21], exec; v_cmpx_lt_f32 vcc, 0, v2; s_mov_b64 s[22:23], exec;
/// s_wqm_b64 exec, exec. So s20 has every lane, and s22 the ones that are still on.
const NARROW: &[u32] = &[0xbe94_047e, 0x7c22_0480, 0xbe96_047e, 0xbefe_0a7e];
/// v_mov_b32 v0, 0
const CLEAR: &[u32] = &[0x7e00_0280];
/// v_mov_b32 v0, 1.0
const SET: &[u32] = &[0x7e00_02f2];
/// s_mov_b64 exec, s[20:21]
const ALL: &[u32] = &[0xbefe_0414];
/// s_mov_b64 exec, s[22:23]
const EXACT: &[u32] = &[0xbefe_0416];
/// v_cmp_lt_f32 vcc, 1.0, v2
const COMPARE: &[u32] = &[0x7c02_04f2];
/// s_and_saveexec_b64 s[24:25], vcc
const IF: &[u32] = &[0xbe98_246a];
/// s_cbranch_execz over one word.
const SKIP: &[u32] = &[0xbf88_0001];
/// s_mov_b64 exec, s[24:25]
const END_IF: &[u32] = &[0xbefe_0418];
/// exp mrt0 v0, v0, v0, v0 done vm
const EXPORT: &[u32] = &[0xf800_180f, 0];

fn result(parts: &[&[u32]], kind: u32) -> Result<(), String> {
    let words = [ATTRIBUTE, &parts.concat(), EXPORT, &[S_ENDPGM]].concat();
    let mut binary = support::binary(ShaderStage::Pixel, &words);
    binary.registers.user_sgprs[3] = kind << 28;
    let compiled = compile(&binary).map_err(|error| error.to_string())?;
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    Ok(())
}

fn check(accepted: &[(&str, &[&[u32]])], refused: &[(&str, &[&[u32]])]) {
    let wrong = accepted.iter().filter_map(|(name, parts)| {
        let error = result(parts, 9).err()?;
        Some(format!("{name}: {error}"))
    });
    let missed = refused.iter().filter_map(|(name, parts)| {
        let found = result(parts, 9);
        let by_name = matches!(&found, Err(error) if error.contains(REASON));
        (!by_name).then(|| format!("{name}: {found:?}"))
    });
    let wrong: Vec<String> = wrong.chain(missed).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_write_is_only_read_where_its_lane_was_on_before() {
    // s_mov_b64 s[20:21], exec; s_wqm_b64 exec, exec
    let every = &[0xbe94_047e, 0xbefe_0a7e];
    // s_and_b64 exec, exec, s[22:23]
    let and = &[0x87fe_167e];
    // v_mov_b32 v5, 0; v_mov_b32 v5, 1.0 under the narrow mask; then in whole-quad mode
    // v_mov_b32 v7, v5, which has no old value. A lane that was off has 0 in v5.
    let start: &[u32] = &[0x7e0a_0280, 0xbe94_047e, 0x7c22_0480, 0x7e0a_02f2];
    let copy: &[u32] = &[0xbe96_047e, 0xbefe_0a7e, 0x7e0e_0305];
    check(
        &[
            ("every lane was on", &[CLEAR, every, SET, ALL]),
            ("the exact mask", &[CLEAR, NARROW, SET, EXACT]),
            ("an AND with it", &[CLEAR, NARROW, SET, and]),
            ("every lane writes it", &[CLEAR, NARROW, SET, ALL, CLEAR]),
            ("no old value, a constant", &[NARROW, SET, ALL]),
        ],
        &[
            ("every lane is on again", &[CLEAR, NARROW, SET, ALL]),
            // v_mov_b32 v0, v7
            (
                "no old value, another lane's",
                &[start, copy, ALL, &[0x7e00_0307]],
            ),
            ("an export in whole-quad mode", &[CLEAR, NARROW]),
        ],
    );
}

#[test]
fn nested_masks_and_branches_are_followed() {
    let masked: &[&[u32]] = &[CLEAR, NARROW, COMPARE, IF, SET, END_IF];
    let branch: &[&[u32]] = &[CLEAR, NARROW, COMPARE, IF, SKIP, SET, END_IF];
    // s_cbranch_vccz over one word, then s_endpgm. A lane that was off has VCC clear here,
    // and the hardware's other lanes don't: the wave goes on, and that lane ends. So not
    // every lane that branched comes back.
    let ends: &[&[u32]] = &[CLEAR, NARROW, COMPARE, &[0xbf86_0001, S_ENDPGM]];
    let then = |parts: &[&[u32]], end: &[u32]| [&parts.concat(), end].concat();
    let cases = [masked, branch, ends].map(|parts| [EXACT, ALL].map(|end| then(parts, end)));
    let [[masked, masked_all], [branch, branch_all], [ends, ends_all]] = &cases;
    check(
        &[
            ("a mask", &[masked]),
            ("a branch", &[branch]),
            ("a branch past an end", &[ends]),
        ],
        &[
            ("a mask", &[masked_all]),
            ("a branch", &[branch_all]),
            ("a branch past an end", &[ends_all]),
        ],
    );
}

#[test]
fn a_mask_made_in_whole_quad_mode_is_only_right_where_the_lane_was_on() {
    // s_and_b64 exec, vcc, s[22:23]; s_mov_b64 exec, vcc; v_cndmask_b32 v0, v0, v2, vcc
    let (and, vcc, select) = (&[0x87fe_166a], &[0xbefe_046a], &[0x0000_0500]);
    check(
        &[
            ("an AND with the exact mask", &[CLEAR, NARROW, COMPARE, and]),
            (
                "a select under it",
                &[CLEAR, NARROW, COMPARE, EXACT, select],
            ),
        ],
        &[
            ("an export under it", &[CLEAR, NARROW, COMPARE, vcc]),
            (
                "a select under every lane",
                &[CLEAR, NARROW, COMPARE, ALL, select],
            ),
        ],
    );
}

#[test]
fn a_loop_that_leaves_a_doubt_is_refused() {
    // s_mov_b32 s16, 0; the body; s_add_i32 s16, s16, 1; s_cmp_lt_i32 s16, 4;
    // s_cbranch_scc1 back.
    let repeated = |body: &[&[u32]]| {
        let body = body.concat();
        let back = 0x1_0000 - (body.len() as u32 + 3);
        let end = [0x8110_8110, 0xbf04_8410, 0xbf85_0000 | back];
        [&[0xbe90_0380][..], &body, &end].concat()
    };
    // Here EXEC is back to every lane, but v0 is still in doubt. With every lane on before
    // whole-quad mode, nothing is. (A loop that overwrites v0 again in each turn is refused
    // too: a write under the loop's own predicate doesn't clear the doubt.)
    let every: &[u32] = &[0xbe94_047e, 0xbefe_0a7e];
    let (left, none) = (repeated(&[NARROW, SET, ALL]), repeated(&[every, SET, ALL]));
    // Only the next turn reads v0 in doubt: v_mov_b32 v4, v0 first in the body. After the
    // loop v_mov_b32 v0, v4. A lane that was off copies the hardware's 1.0 there, and the
    // module's 0.
    let next = repeated(&[&[0x7e08_0300], NARROW, SET, ALL]);
    let name = "the next turn";
    check(
        &[(name, &[CLEAR, &none])],
        &[
            (name, &[CLEAR, &left]),
            ("only the next turn", &[CLEAR, &next, &[0x7e00_0304]]),
        ],
    );
}

/// Only the coordinates that the T#'s type has are read: v2 and v3, and for layers, a volume
/// or a cube, v4 too.
#[test]
fn an_image_reads_as_many_coordinates_as_its_type_has() {
    // v_mov_b32 v3, 0; v_mov_b32 v4, 0; then in whole-quad mode v_mov_b32 v4, 1.0; then for
    // every lane, image_sample v[0:3], v[2:4], s[0:7], s[8:11] dmask:0xf.
    let parts: [&[u32]; 5] = [
        &[0x7e06_0280, 0x7e08_0280],
        NARROW,
        &[0x7e08_02f2],
        ALL,
        &[0xf080_0f00, 0x0040_0002],
    ];
    assert_eq!(result(&parts, 9), Ok(()), "2D");
    for (name, kind) in [("3D", 10), ("cube", 11), ("2D array", 13)] {
        let error = result(&parts, kind).expect_err(name);
        let found = error.contains("Vgpr(4)") && error.contains(REASON);
        assert!(found, "{name}: {error}");
    }
}

#[test]
fn it_is_refused_on_gfx10_too() {
    // v_mov_b32 v1, s0; v_mov_b32 v0, 0; s_mov_b64 s[4:5], exec; v_cmpx_lt_f32 0, v1;
    // s_mov_b64 s[6:7], exec; s_wqm_b64 exec, exec; v_mov_b32 v0, 1.0
    let start = [
        0x7e02_0200,
        0x7e00_0280,
        0xbe84_047e,
        0x7c22_0280,
        0xbe86_047e,
        0xbefe_0a7e,
        0x7e00_02f2,
    ];
    // s_mov_b64 exec, s[6:7], or s[4:5]
    let end = |exec| compile(&exporting(&[&start[..], &[exec]].concat()));
    assert!(end(0xbefe_0406).is_ok());
    let error = end(0xbefe_0404).expect_err("every lane").to_string();
    assert!(error.contains(REASON), "{error}");
}
