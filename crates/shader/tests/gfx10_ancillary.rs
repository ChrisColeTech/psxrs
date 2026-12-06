//! The pixel ancillary input (`SPI_PS_INPUT_ENA` bit 13): `layer << 16 | sample << 8 |
//! primitive class`, from the draw's facts. The interpreter loads the word from the same facts
//! and the world's layer. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::pixel::exporting;
use gfx10_support::world::World;
use shader::{ShaderBinary, compile};

const WORLDS: u64 = 64;
/// The perspective-center weights (v0, v1), then the ancillary word (v2).
const WEIGHTS_ANCILLARY: u32 = 0x2002;
/// The weights, window x and y, then the ancillary word (v4).
const AFTER_POSITION: u32 = 0x2302;
/// `v_bfe_u32 v0, v2, 0, 2` (the class), `v_bfe_u32 v0, v2, 8, 4` (the sample),
/// `v_lshrrev_b32 v0, 16, v2` (the layer), `v_mov_b32 v0, v2` (the word).
const FIELDS: [&[u32]; 4] = [
    &[0xd548_0000, 0x0209_0102],
    &[0xd548_0000, 0x0211_1102],
    &[0x2c00_0490],
    &[0x7e00_0302],
];
/// `v_mov_b32 v0, v4`.
const WORD_IN_V4: [u32; 1] = [0x7e00_0304];

fn binary(body: &[u32], enable: u32, (class, layers): (u32, u32)) -> ShaderBinary {
    let mut binary = exporting(body);
    binary.registers.ps_input_enable = enable;
    binary.registers.primitive_class = Some(class);
    binary.registers.per_sample = Some(false);
    binary.registers.target_layers = Some(layers);
    binary
}

/// The translation agrees with the interpreter in every world; returns the module.
fn agrees(binary: ShaderBinary) -> Vec<u32> {
    let program = Program::new(binary);
    for seed in 0..WORLDS {
        let compared = program.compare(&World::new(seed, 16));
        compared.unwrap_or_else(|text| panic!("seed {seed}: {text}"));
    }
    if let Some(Err(message)) = support::validate(&program.compiled.spirv) {
        panic!("spirv-val: {message}");
    }
    program.compiled.spirv
}

#[test]
fn one_layer_makes_the_word_the_class() {
    for class in 0..=3 {
        for body in FIELDS {
            agrees(binary(body, WEIGHTS_ANCILLARY, (class, 1)));
        }
        let program = Program::new(binary(FIELDS[3], WEIGHTS_ANCILLARY, (class, 1)));
        let exported = program.interpreted(&World::new(0, 16), false);
        assert_eq!(exported[0], class);
    }
}

#[test]
fn more_layers_read_the_fragments_layer() {
    for body in FIELDS {
        agrees(binary(body, WEIGHTS_ANCILLARY, (3, 8)));
    }
    // After the window position: v4.
    let module = agrees(binary(&WORD_IN_V4, AFTER_POSITION, (2, 8)));
    // OpCapability Geometry (2 words, opcode 17, capability 2).
    assert!(module.windows(2).any(|pair| pair == [0x0002_0011, 2]));
}

#[test]
fn a_missing_fact_is_refused_by_name() {
    let refused = |change: fn(&mut ShaderBinary), expected: &str| {
        let mut binary = binary(FIELDS[3], WEIGHTS_ANCILLARY, (2, 1));
        change(&mut binary);
        let error = compile(&binary).expect_err("refused").to_string();
        assert!(error.contains(expected), "{error}");
    };
    refused(
        |binary| binary.registers.primitive_class = None,
        "the ancillary input needs the draw's primitive class",
    );
    refused(
        |binary| binary.registers.primitive_class = Some(4),
        "a primitive class from 0 to 3",
    );
    refused(
        |binary| binary.registers.per_sample = None,
        "whether the draw runs the program per sample",
    );
    refused(
        |binary| binary.registers.per_sample = Some(true),
        "per-sample shading",
    );
    refused(
        |binary| binary.registers.target_layers = None,
        "the number of layers in the draw's target",
    );
}

#[test]
fn an_unread_ancillary_needs_no_fact() {
    // v_mov_b32 v0, v1: the weights only.
    let mut binary = exporting(&[0x7e00_0301]);
    binary.registers.ps_input_enable = WEIGHTS_ANCILLARY;
    compile(&binary).unwrap_or_else(|error| panic!("{error}"));
}
