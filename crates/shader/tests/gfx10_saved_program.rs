//! Opt-in: lists a program that `PSXRS_AGC_DUMP_MEMORY` saved from a run, for working out what
//! a stop in a title's draw looks like. `PSXRS_GFX10_PROGRAM` names the saved memory file (it
//! starts at the program's first word); `PSXRS_GFX10_WAVE=64` reads it as a wave64 program
//! (wave32 otherwise). The listing goes to `target/shader-gfx10-saved.txt`: it is game code and
//! stays under `target`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::fmt::Write as _;
use std::path::Path;

use gfx10_support::text;
use shader::disassemble_gfx10;
use shader::gfx10::WaveSize;

/// `s_endpgm`.
const END: u32 = 0xbf81_0000;

#[test]
fn list_a_saved_program() {
    let Some(file) = std::env::var_os("PSXRS_GFX10_PROGRAM") else {
        println!("skipped: set PSXRS_GFX10_PROGRAM to a saved program");
        return;
    };
    let bytes = std::fs::read(&file).expect("the saved program");
    let words = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word));
    let end = words
        .clone()
        .position(|word| word == END)
        .expect("an s_endpgm");
    let wave = match std::env::var("PSXRS_GFX10_WAVE").as_deref() {
        Ok("64") => WaveSize::Wave64,
        _ => WaveSize::Wave32,
    };
    let decoded = disassemble_gfx10(wave, &bytes[..(end + 1) * 4]).expect("decodes");
    let mut list = String::new();
    for instruction in &decoded {
        let word = instruction.offset / 4;
        writeln!(list, "{word:04x}  {}", text::print(instruction)).expect("write");
    }
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shader-gfx10-saved.txt");
    std::fs::write(&target, list).expect("write the listing");
    println!("{} instructions in {}", decoded.len(), target.display());
}
