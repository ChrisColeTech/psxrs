//! **Diagnostic, opt-in.** With `PSXRS_DIAG_DRAW_LISTING` naming a dumped `<hash>.bin` (from
//! `PSXRS_DIAG_SHADER_DUMP`), prints its decoded instructions: offset, mnemonic and operands.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::path::Path;

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// The stage's name in the dump's text.
fn stage(text: &str) -> ShaderStage {
    if text.contains("stage Pixel") {
        ShaderStage::Pixel
    } else if text.contains("stage Vertex") {
        ShaderStage::Vertex
    } else if text.contains("stage Compute") {
        ShaderStage::Compute
    } else {
        ShaderStage::Mesh
    }
}

/// The user data words the dump wrote (`user [00000000, ...]`).
fn user(text: &str) -> Vec<u32> {
    let line = text
        .lines()
        .find(|it| it.starts_with("user ["))
        .unwrap_or("");
    let inner = line.trim_start_matches("user [").trim_end_matches(']');
    inner
        .split(", ")
        .filter(|word| !word.is_empty())
        .map(|word| u32::from_str_radix(word, 16).expect("a user word"))
        .collect()
}

#[test]
fn list_a_dumped_program() {
    let Ok(path) = std::env::var("PSXRS_DIAG_DRAW_LISTING") else {
        println!("skipped: set PSXRS_DIAG_DRAW_LISTING to a dumped <hash>.bin");
        return;
    };
    let path = Path::new(&path);
    let bin = std::fs::read(path).expect("the dump");
    let text = std::fs::read_to_string(path.with_extension("txt")).expect("its text");
    let mut registers = ShaderRegisters::graphics(user(&text), 0);
    registers.ps_input_enable = 0;
    let binary = ShaderBinary {
        generation: Generation::Gfx7,
        stage: stage(&text),
        code: bin,
        registers,
    };
    let instructions = shader::disassemble(Generation::Gfx7, &binary.code).expect("decodes");
    for instruction in &instructions {
        println!(
            "{:04x} {:20} {:?} {:?} -> {:?}",
            instruction.offset,
            instruction.mnemonic(),
            instruction.control,
            instruction.sources,
            instruction.destination
        );
    }
}
