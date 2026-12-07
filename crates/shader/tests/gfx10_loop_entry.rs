//! A V# written just before a loop, read inside it (GTA VI's `shaders.rpf@3294423` and some 450
//! more: `s_load_dwordx4 s[40:43]` in a block the lane may skip, then a loop that fetches
//! through it). The lane is in the loop only where it was on before it (`loop_implies.rs`), so
//! it reads the V# that block wrote, which the draw works out. A lane-dependent loop before the
//! branch puts loop variables into the block's predicate, as in the game. Against the
//! interpreter; the same loop after the branch's lanes meet again is refused. `llvm-mc
//! -mcpu=gfx1013` (wave64) assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::fetch::{self, Tables};
use gfx10_support::vertex::{EXPORT, binary, descriptor};
use shader::{compile, fetch_plan};

/// v[0:3] = 0, v6 = 0; s[20:23] = s[8:11]; FIRST: `v_cmpx_lt_u32 s25, v5`, out when EXEC is
/// empty, s25 += 1, round while s25 < 3; EXEC back; `v_cmp_gt_u32 vcc, 25, v5`,
/// `s_and_saveexec_b64 s[30:31], vcc`, `s_cbranch_execz` END; s[20:23] = s[16:19]; s24 = 2;
/// LOOP: `buffer_load_format_xyzw v[0:3], v5, s[20:23], s12 idxen`; v6 += v0; s24 -= 1;
/// round while s24 != 0; END: `s_or_b64 exec, exec, s[30:31]`; v0 = v6.
const ENTERED: [u32; 29] = [
    0x7e00_0280,
    0x7e02_0280,
    0x7e04_0280,
    0x7e06_0280,
    0x7e0c_0280,
    0xbe94_0408,
    0xbe96_040a,
    0xbe9a_047e,
    0xbe99_0380,
    0x7da2_0a19,
    0xbf88_0003,
    0x8019_8119,
    0xbf0a_8319,
    0xbf85_fffb,
    0xbefe_041a,
    0x7d88_0a99,
    0xbe9e_246a,
    0xbf88_0009,
    0xbe94_0410,
    0xbe96_0412,
    0xbe98_0382,
    0xe00c_2000,
    0x0c05_0005,
    0x4a0c_0106,
    0x8098_8118,
    0xbf07_8018,
    0xbf85_fffa,
    0x88fe_1e7e,
    0x7e00_0306,
];

/// The fetch's V#s: the one before the branch (s[8:11]) and the branch's (s[16:19]), at
/// other addresses and with other strides.
fn tables() -> Tables {
    let word = 1 << 28 | 77 << 12 | 0xfac;
    let mut user_data = descriptor(16, 40, word).to_vec();
    user_data.extend([4, 0, 0, 0]);
    let mut branch = descriptor(12, 60, word);
    branch[0] = 0x2007;
    user_data.extend(branch);
    Tables {
        user_data,
        memory: std::collections::BTreeMap::new(),
    }
}

#[test]
fn a_v_sharp_written_before_its_loop_agrees_with_the_interpreter() {
    let binary = binary(&[&ENTERED, &EXPORT], 12);
    let plan = fetch_plan(&binary).expect("a plan");
    assert_eq!(plan.loads(), 1);
    let tables = tables();
    let buffers = fetch::evaluate(&plan, &tables);
    assert_eq!(buffers[0].address() as u32, 0x2007, "the branch's V#");
    let program = fetch::program(&binary, &buffers);
    // Vertices 0 to 24 fetch twice from the branch's V#; the others export zeros.
    let mut seen = std::collections::BTreeSet::new();
    for vertex in 0..50_u32 {
        let world = fetch::world(u64::from(vertex), &tables, &buffers, [vertex, 3]);
        let world = world.expect("a small reach");
        let agreement = program
            .compare(&world)
            .unwrap_or_else(|text| panic!("{vertex}: {text}"));
        seen.insert(format!("{:?}", agreement.exports));
    }
    assert!(seen.len() > 20, "{} results", seen.len());
}

#[test]
fn a_v_sharp_written_on_one_arm_is_refused_after_the_arms_meet() {
    // END moved before `s_mov_b32 s24, 2`: the loop runs for every lane, and lanes that
    // skipped the branch may see either V#.
    let mut words = ENTERED[..20].to_vec();
    words[17] = 0xbf88_0002;
    words.extend([0x88fe_1e7e, 0xbe98_0382]);
    words.extend(&ENTERED[21..27]);
    words.push(0x7e00_0306);
    let mut binary = binary(&[&words, &EXPORT], 12);
    binary.registers.buffer_shapes =
        vec![shader::BufferShape::of([0, 16 << 16, 1, 77 << 12]).expect("a shape")];
    let error = compile(&binary).expect_err("refused").to_string();
    // The lane's V# isn't the wave's either (`kept_words/wave_words.rs`), which stops it first.
    let named = ["changes in its loop", "the wave's word may differ"];
    assert!(named.iter().any(|it| error.contains(it)), "{error}");
}
