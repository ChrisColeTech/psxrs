#![allow(clippy::expect_used)]

//! Modules made from their keys, against the same programs compiled with the draw's whole
//! words, as the renderer did for every draw before it kept modules.

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, WordPath};

use super::super::module_key::SHAPE_BITS;
use super::tests::{SAMPLE, WEIGHTS, bytes, pixel, sample_table, with_export};
use super::{Key, Module};

fn whole(code: &[u32], registers: ShaderRegisters) -> Result<shader::CompiledShader, String> {
    let compiled = shader::compile(&ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Pixel,
        code: bytes(code).to_vec(),
        registers,
    });
    compiled.map_err(|error| error.to_string())
}

/// Compares the two, and answers whether they compiled.
fn same(key: &Key, whole: Result<shader::CompiledShader, String>) -> bool {
    match (whole, Module::compile(key, 0)) {
        (Ok(whole), Ok(kept)) => {
            assert!(whole.spirv == *kept.spirv, "another module");
            let mut plan = whole.resources;
            for buffer in &mut plan.buffers {
                buffer.descriptor = None;
            }
            for image in &mut plan.images {
                image.descriptor = None;
            }
            for sampler in &mut plan.samplers {
                sampler.descriptor = None;
            }
            assert_eq!(plan, kept.resources);
            true
        }
        (whole, kept) => {
            let whole = whole.expect_err("both refused");
            let Err(kept) = kept else {
                panic!("translated whole, refused as kept");
            };
            let kept = kept.to_string();
            assert!(kept.ends_with(&whole), "{kept} is not {whole}");
            false
        }
    }
}

/// The bits that the key leaves out change nothing, whatever they are. Only the T# type that
/// isn't translated (14, 2D MSAA) is refused, in the second compile, and with the same reason.
#[test]
fn the_bits_left_out_change_nothing() {
    let mut seed = 0x1234_5678u32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let (mut compiled, mut refused) = (0, 0);
    for round in 0..200 {
        let kind = [9, 10, 11, 13, 14][round % 5];
        let mut words = |count: usize| {
            let mut words: Vec<u32> = (0..count).map(|_| random()).collect();
            words[3] = words[3] & !SHAPE_BITS | kind << 28;
            words
        };
        let tables = vec![(WordPath::user_data(0).behind(0), words(8))];
        let direct = (with_export(&SAMPLE), words(12), Vec::new());
        for (code, user, tables) in [direct, (sample_table(), words(8), tables)] {
            let first = pixel(&code, WEIGHTS, &user);
            let second = first.clone().with_tables(tables.clone());
            for (key, tables, assumed) in [(first, Vec::new(), true), (second, tables, false)] {
                let mut registers = ShaderRegisters::graphics(user.clone(), WEIGHTS);
                registers.preserves_special_floats = Some(true);
                registers.assume_2d_images = assumed;
                registers.tables = tables;
                let count = match same(&key, whole(&code, registers)) {
                    true => &mut compiled,
                    false => &mut refused,
                };
                *count += 1;
            }
        }
    }
    // 200 rounds of two programs, compiled twice; type 8 fails the second compile.
    assert_eq!((compiled, refused), (720, 80));
}
