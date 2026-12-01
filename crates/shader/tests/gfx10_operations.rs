//! Each gfx10 operation with a rule gives what the interpreter gives, on edge inputs. The
//! interpreter was written from the ISA text and shares nothing with the translator.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::compare::Program;
use gfx10_support::operations::{CASES, PREPARE, inputs};
use gfx10_support::world::World;
use shader::{ColorFormat, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// `exp mrt0, v3, off, off, off done vm`, `s_endpgm`.
const EXPORT: [u32; 3] = [0xf800_1801, 0x0000_0003, 0xbf81_0000];
/// `SPI_SHADER_COL_FORMAT` values for target 0.
const RED_32: u32 = 1;
const RED_ALPHA_32: u32 = 3;
const ALL_32: u32 = 9;

fn pixel(words: &[u32], user_data: usize, color_formats: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::graphics(vec![0; user_data], 0);
    registers.color_formats = color_formats;
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Pixel,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// Compares over the edge inputs and returns the number of different results.
fn check(name: &str, program: &Program) -> usize {
    let mut world = World::new(0, 3);
    let mut seen = std::collections::BTreeSet::new();
    for input in inputs() {
        world.user_data = input.to_vec();
        match program.compare(&world) {
            Ok(agreement) => seen.insert(format!("{:?}", agreement.exports)),
            Err(difference) => panic!("{name} on {input:08x?}: {difference}"),
        };
    }
    seen.len()
}

#[test]
fn every_operation_agrees_with_the_interpreter() {
    for case in &CASES {
        let words = [&PREPARE, case.words, &EXPORT].concat();
        let program = Program::new(pixel(&words, 3, RED_32));
        let distinct = check(case.name, &program);
        assert!(distinct > 1, "{}: one result for every input", case.name);
    }
}

/// The flag that `v_rcp_iflag_f32` can raise isn't read here. Its module is `v_rcp_f32`'s, so
/// what the device gives for that one holds for both.
#[test]
fn a_reciprocal_that_can_raise_a_flag_is_the_plain_one() {
    let [flagged, plain] = [0x7e06_5700, 0x7e06_5500].map(|word| {
        let words = [&PREPARE[..], &[word], &EXPORT].concat();
        Program::new(pixel(&words, 3, RED_32))
    });
    assert_eq!(flagged.compiled.spirv, plain.compiled.spirv);
    assert!(check("v_rcp_iflag_f32", &flagged) > 1);
}

#[test]
fn every_colour_format_exports_what_its_registers_hold() {
    // A 16-bit format takes v0 and v1 as they are: exp mrt0, v0, v0, v1, v1 done compr vm.
    let compressed = [0xf800_1c0f, 0x0000_0100, 0xbf81_0000];
    for format in 4..=8 {
        let words = [&PREPARE[..], &compressed].concat();
        let program = Program::new(pixel(&words, 3, format));
        let name = format!("{:?}", ColorFormat::of(format, 0));
        let integers = program.compiled.spirv.len();
        assert!(check(&name, &program) > 100, "{name}: {integers} words");
    }
    let separate = [
        // exp mrt0, v0, off, off, v1 done vm
        (RED_ALPHA_32, [0xf800_1809, 0x0100_0000, 0xbf81_0000]),
        // exp mrt0, v0, v1, v2, v3 done vm
        (ALL_32, [0xf800_180f, 0x0302_0100, 0xbf81_0000]),
    ];
    for (format, export) in separate {
        let words = [&PREPARE[..], &export].concat();
        let program = Program::new(pixel(&words, 3, format));
        assert!(check("a 32-bit format", &program) > 100);
    }
}

/// An export the colour format does not describe: no format, the wrong packing, and a
/// channel the target does not take.
#[test]
fn an_export_that_its_colour_format_does_not_describe_is_refused() {
    let compressed = [0xf800_1c0f, 0x0000_0100, 0xbf81_0000];
    let separate = [0xf800_1809, 0x0100_0000, 0xbf81_0000];
    for (format, export, part) in [
        (0, separate, "target 0 has no format"),
        (9, compressed, "does not fit compressed = true"),
        (4, separate, "does not fit compressed = false"),
        (RED_32, separate, "does not take channels 0x9"),
    ] {
        let words = [&PREPARE[..], &export].concat();
        let error = shader::compile(&pixel(&words, 3, format)).expect_err("refused");
        let text = error.to_string();
        assert!(text.contains("field colour format"), "{text}");
        assert!(text.contains(part), "{text}");
        assert!(text.ends_with("(word 0x4)"), "{text}");
    }
}
