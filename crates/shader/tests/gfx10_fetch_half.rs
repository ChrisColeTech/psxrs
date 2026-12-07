//! The D16 formatted loads, against the interpreter, in every format with a rule: 16-bit
//! values two to a register, the kept half of a lone channel, and the formats refused by
//! name. The conversions are the references' (`translate/gfx10/formatted_half.rs`).
//! `llvm-mc -mcpu=gfx1013` assembled the programs.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::collections::BTreeSet;

use gfx10_support::fetch::{self, Tables};
use gfx10_support::interpreter::layout;
use gfx10_support::vertex::{EXPORT, binary, descriptor};
use shader::{BufferShape, Error, FetchPlan, ShaderBinary, compile, fetch_plan};

const PRESET_V0: [u32; 2] = [0x7e00_02ff, 0x1234_5678];
const PRESET_V1: [u32; 2] = [0x7e02_02ff, 0x1234_5678];
/// buffer_load_format_d16_xyzw v[0:1], then _xy v0, _xyz v[0:1], _hi_x v0, and _x v0 (refused),
/// each from v5, s[8:11], s12 idxen.
const XYZW: [u32; 2] = [0xe20c_2000, 0x0c02_0005];
const XY: [u32; 2] = [0xe204_2000, 0x0c02_0005];
const XYZ: [u32; 2] = [0xe208_2000, 0x0c02_0005];
const HI_X: [u32; 2] = [0xe098_2000, 0x0c02_0005];
const X: [u32; 2] = [0xe200_2000, 0x0c02_0005];
/// v_mov_b32 v2, v0; v3, v1; v1, v0; v3, v0.
const V2_V0: [u32; 1] = [0x7e04_0300];
const V3_V1: [u32; 1] = [0x7e06_0301];
const V1_V0: [u32; 1] = [0x7e02_0300];
const V3_V0: [u32; 1] = [0x7e06_0300];

fn tables(descriptor: [u32; 4], scalar: u32) -> Tables {
    let mut user_data = descriptor.to_vec();
    user_data.push(scalar);
    Tables {
        user_data,
        memory: std::collections::BTreeMap::new(),
    }
}

/// How many different results the draw's vertices gave (each agreed with the interpreter).
fn compare(plan: &FetchPlan, binary: &ShaderBinary, tables: &Tables, vertices: &[u32]) -> usize {
    let buffers = fetch::evaluate(plan, tables);
    let program = fetch::program(binary, &buffers);
    let mut seen = BTreeSet::new();
    for (seed, vertex) in (0..).zip(vertices) {
        let world = fetch::world(seed, tables, &buffers, [*vertex, 3]).expect("a small reach");
        match program.compare(&world) {
            Ok(agreement) => seen.insert(format!("{:?}", agreement.exports)),
            Err(text) => panic!("{:08x?}, vertex {vertex}: {text}", tables.user_data),
        };
    }
    seen.len()
}

/// Whether a format's D16 load has a rule: no 32-bit float, no normalized or scaled number of
/// more than 11 bits.
fn has_rule(format: u32) -> bool {
    let (widths, number) = layout(format).expect("a format");
    let widest = widths.iter().copied().max().expect("a width");
    match number {
        "UINT" | "SINT" => true,
        "FLOAT" => widest < 32,
        _ => widest <= 11,
    }
}

#[test]
fn every_d16_load_agrees_with_the_interpreter() {
    let programs: [Vec<&[u32]>; 4] = [
        vec![&XYZW, &V2_V0, &V3_V1, &EXPORT],
        vec![&XY, &V1_V0, &V2_V0, &V3_V0, &EXPORT],
        vec![&PRESET_V1, &XYZ, &V2_V0, &V3_V1, &EXPORT],
        vec![&PRESET_V0, &HI_X, &V1_V0, &V2_V0, &V3_V0, &EXPORT],
    ];
    let vertices: Vec<u32> = (0..300).collect();
    let mut tested = 0;
    for parts in &programs {
        let binary = binary(parts, 5);
        let plan = fetch_plan(&binary).expect("a plan");
        for format in (1..128).filter(|format| layout(*format).is_some() && has_rule(*format)) {
            for (stride, selects) in [(17, 0xfac), (3, 0x977), (36, 0x249)] {
                let word = 1 << 28 | format << 12 | selects;
                let tables = tables(descriptor(stride, 290, word), 1);
                compare(&plan, &binary, &tables, &vertices);
                tested += 1;
            }
        }
    }
    assert!(tested > 300, "{tested}");
}

/// What has no rule is refused by name, and nothing else is.
#[test]
fn the_forms_without_a_rule_are_refused_by_name() {
    let float = BufferShape::of([0, 16 << 16, 1, 77 << 12 | 0xfac]).expect("a shape");
    let refused = |parts: &[&[u32]], word: u32| {
        let mut binary = binary(parts, 5);
        let shape = BufferShape::of([0, 16 << 16, 1, word]).unwrap_or(float);
        binary.registers.buffer_shapes = vec![shape];
        compile(&binary).expect_err("refused").to_string()
    };
    let one = 1 << 28 | 0xfac;
    // 16_16 UINT.
    let text = refused(&[&X, &V3_V0, &EXPORT], one | 27 << 12);
    assert!(text.contains("the references disagree"), "{text}");
    // 32_32_32_32 FLOAT: both references round it toward zero.
    let text = refused(&[&XYZW, &V2_V0, &V3_V1, &EXPORT], one | 77 << 12);
    assert!(text.contains("float component of 32 bits"), "{text}");
    // 16_16_16_16 UNORM: more than 11 bits.
    let text = refused(&[&XYZW, &V2_V0, &V3_V1, &EXPORT], one | 65 << 12);
    assert!(
        text.contains("normalized or scaled component of 16 bits"),
        "{text}"
    );
    let _: Option<Error> = None;
}
