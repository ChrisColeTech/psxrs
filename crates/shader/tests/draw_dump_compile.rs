//! **Diagnostic, opt-in.** With `PSXRS_DIAG_DRAW_COMPILE` naming a dumped `<hash>.bin` (from
//! `PSXRS_DIAG_SHADER_DUMP`), compiles it with its dumped user data and pixel inputs and prints
//! the result or the refusal. Nothing is checked; it passes unless the files can't be read.
#![allow(clippy::expect_used, clippy::panic)]

use std::path::Path;

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

fn stage(text: &str) -> ShaderStage {
    if text.contains("stage Pixel") {
        ShaderStage::Pixel
    } else {
        ShaderStage::Vertex
    }
}

fn user(text: &str) -> Vec<u32> {
    let line = text
        .lines()
        .find(|line| line.starts_with("user "))
        .unwrap_or("");
    let list = line.trim_start_matches("user ").trim_matches(['[', ']']);
    list.split(", ")
        .filter(|word| !word.is_empty())
        .map(|word| u32::from_str_radix(word.trim_start_matches("0x"), 16).expect("a user word"))
        .collect()
}

fn enable(text: &str) -> u32 {
    let line = text
        .lines()
        .find(|line| line.starts_with("ps_input_enable "));
    let word = line
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("0");
    u32::from_str_radix(word.trim_start_matches("0x"), 16).expect("a pixel input mask")
}

#[test]
fn compile_a_dumped_program() {
    let Ok(path) = std::env::var("PSXRS_DIAG_DRAW_COMPILE") else {
        println!("skipped: set PSXRS_DIAG_DRAW_COMPILE to a dumped <hash>.bin");
        return;
    };
    let path = Path::new(&path);
    let code = std::fs::read(path).expect("the dump");
    let text = std::fs::read_to_string(path.with_extension("txt")).expect("its text");
    let registers = ShaderRegisters::graphics(user(&text), enable(&text));
    let binary = ShaderBinary {
        generation: Generation::Gfx7,
        stage: stage(&text),
        code,
        registers,
    };
    match shader::compile(&binary) {
        Ok(compiled) => println!("compiles: {} SPIR-V words", compiled.spirv.len()),
        Err(error) => println!("refused: {error}"),
    }
}
