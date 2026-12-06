//! A formatted load inside a loop (GTA VI's vertex programs that read a lane back in the loop
//! they fetch in): each pass of the body numbers its loads from where the pass began, so the
//! draw sees one load. Against the interpreter; a load whose V# changes in the loop is refused
//! (the draw works the V# out on the CPU). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::fetch::{self, Tables};
use gfx10_support::vertex::{EXPORT, binary, descriptor};
use shader::{compile, fetch_plan};

/// s20 = 2; v6 = 0; LOOP: buffer_load_format_xyzw v[0:3], v5, s[8:11], s12 idxen; v6 += v0;
/// s20 -= 1; s_cmp_lg_u32 s20, 0; s_cbranch_scc1 LOOP; v0 = v6.
const IN_A_LOOP: [u32; 9] = [
    0xbe94_0382,
    0x7e0c_0280,
    0xe00c_2000,
    0x0c02_0005,
    0x4a0c_0106,
    0x8094_8114,
    0xbf07_8014,
    0xbf85_fffa,
    0x7e00_0306,
];

#[test]
fn a_formatted_load_in_a_loop_agrees_with_the_interpreter() {
    let binary = binary(&[&IN_A_LOOP, &EXPORT], 5);
    let plan = fetch_plan(&binary).expect("a plan");
    assert_eq!(plan.loads(), 1);
    let word = 1 << 28 | 77 << 12 | 0xfac;
    let mut user_data = descriptor(16, 40, word).to_vec();
    user_data.push(4);
    let tables = Tables {
        user_data,
        memory: std::collections::BTreeMap::new(),
    };
    let buffers = fetch::evaluate(&plan, &tables);
    let program = fetch::program(&binary, &buffers);
    let mut seen = std::collections::BTreeSet::new();
    for vertex in 0..50_u32 {
        let world = fetch::world(u64::from(vertex), &tables, &buffers, [vertex, 3]);
        let world = world.expect("a small reach");
        let agreement = program
            .compare(&world)
            .unwrap_or_else(|text| panic!("{vertex}: {text}"));
        seen.insert(format!("{:?}", agreement.exports));
    }
    assert!(seen.len() > 30, "{} results", seen.len());
}

#[test]
fn a_formatted_load_whose_v_sharp_changes_in_its_loop_is_refused() {
    // s_add_u32 s8, s8, 4 in the body.
    let mut words = IN_A_LOOP.to_vec();
    words.insert(4, 0x8008_8408);
    words[8] = 0xbf85_fff9;
    let mut binary = binary(&[&words, &EXPORT], 5);
    binary.registers.buffer_shapes =
        vec![shader::BufferShape::of([0, 16 << 16, 1, 77 << 12]).expect("a shape")];
    let error = compile(&binary).expect_err("refused").to_string();
    assert!(error.contains("changes in its loop"), "{error}");
}
