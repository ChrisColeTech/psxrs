//! `v_readfirstlane_b32` in a whole wave. The translation of an accepted shape gives each of
//! the 64 lanes what a 64-lane interpreter gives it, for many masks: none, one lane, and all
//! but lane 0 among them. Each refused shape has a mask where taking it would be wrong.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::compare::Program;
use gfx10_support::evaluator;
use gfx10_support::lane_masks::inputs;
use gfx10_support::lane_shapes::{PROLOGUE, SHAPES, Shape};
use gfx10_support::pixel::{S_ENDPGM, pixel};
use gfx10_support::wave::{LANES, Wave};
use gfx10_support::world::World;
use shader::gfx10::WaveSize;
use shader::{ShaderBinary, compile, disassemble_gfx10};

/// v_cvt_u32_f32 v0, v2: the lane's number, from the pixel's x.
const LANE: u32 = 0x7e00_0f02;
/// exp mrt0, v9, off, off, off done vm
const EXPORT_V9: [u32; 2] = [0xf800_1801, 0x0000_0009];
const USER_WORDS: usize = 4;

fn translated(shape: &Shape) -> ShaderBinary {
    let words = [&[LANE], &PROLOGUE[..], shape.words, &EXPORT_V9, &[S_ENDPGM]];
    pixel(&words.concat(), USER_WORDS)
}

/// v9 in every lane.
fn interpreted(shape: &Shape, input: &[u32]) -> [u32; LANES] {
    let words = [&PROLOGUE[..], shape.words].concat();
    let code: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(input);
    wave.run(&decoded);
    wave.register(9)
}

#[test]
fn an_accepted_shape_gives_every_lane_its_value() {
    for shape in SHAPES.iter().filter(|shape| shape.accepted) {
        let program = Program::new(translated(shape));
        let mut world = World::new(0, USER_WORDS);
        let mut results = std::collections::BTreeSet::new();
        for input in inputs() {
            world.user_data = input.to_vec();
            let expected = interpreted(shape, &input);
            for (lane, expected) in expected.into_iter().enumerate() {
                world.position[0] = lane as f32 + 0.5;
                let found = evaluator::run(&program.compiled.ir, &world);
                let name = shape.name;
                assert!(!found.discarded, "{name}: {input:08x?}, lane {lane}");
                let found = found.exports[0].1[0];
                assert_eq!(found, Some(expected), "{name}: {input:08x?}, lane {lane}");
                results.insert(expected);
            }
        }
        assert!(results.len() > 1, "{}: one result", shape.name);
    }
}

#[test]
fn a_shape_that_may_read_another_value_is_refused() {
    for shape in SHAPES.iter().filter(|shape| !shape.accepted) {
        let name = shape.name;
        let error = compile(&translated(shape)).expect_err(name).to_string();
        assert!(
            error.contains("may differ between lanes"),
            "{name}: {error}"
        );
    }
}

/// The first lane's value isn't always the shared one, so a rule that takes these shapes as if
/// it were would be wrong. A lane shows that by holding neither the shared value nor 7.
#[test]
fn a_refused_shape_reads_another_lanes_value_for_some_masks() {
    for shape in SHAPES.iter().filter(|shape| !shape.accepted) {
        let differs = inputs().any(|input| {
            let results = interpreted(shape, &input);
            results.iter().any(|result| ![input[0], 7].contains(result))
        });
        assert!(differs, "{}", shape.name);
    }
}
