//! **Diagnostic, opt-in.** With `PSXRS_DIAG_DRAW_COMPILE` naming a dumped `<hash>.bin` (from
//! `PSXRS_DIAG_SHADER_DUMP`) and `PSXRS_DIAG_DRAW_SPIRV` naming an output, writes the compiled
//! module's bytes there so `spirv-dis` can read the exact pattern a driver hangs on. Nothing is
//! checked; it passes unless the files can't be read or the program doesn't compile.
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
    let word = text
        .lines()
        .find_map(|line| line.strip_prefix("ps_input_enable "));
    u32::from_str_radix(word.unwrap_or("0").trim_start_matches("0x"), 16).expect("a mask")
}

#[test]
fn write_a_dumped_program() {
    let (Ok(dump), Ok(out)) = (
        std::env::var("PSXRS_DIAG_DRAW_COMPILE"),
        std::env::var("PSXRS_DIAG_DRAW_SPIRV"),
    ) else {
        println!("skipped: set PSXRS_DIAG_DRAW_COMPILE and PSXRS_DIAG_DRAW_SPIRV");
        return;
    };
    let path = Path::new(&dump);
    let code = std::fs::read(path).expect("the dump");
    let text = std::fs::read_to_string(path.with_extension("txt")).expect("its text");
    let registers = ShaderRegisters::graphics(user(&text), enable(&text));
    let binary = ShaderBinary {
        generation: Generation::Gfx7,
        stage: stage(&text),
        code,
        registers,
    };
    let compiled = shader::compile(&binary).expect("compiles");
    let bytes: Vec<u8> = compiled
        .spirv
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    std::fs::write(&out, bytes).expect("the output");
    println!("wrote {} SPIR-V words to {out}", compiled.spirv.len());
}
