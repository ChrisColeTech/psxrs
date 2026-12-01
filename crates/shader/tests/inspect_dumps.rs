//! Prints listings of real programs, for working out what a blocker looks like in context.
//! Opt-in: `PSXRS_SHADER_CENSUS` names the dumps folder and `PSXRS_SHADER_INSPECT` a substring
//! of the compile error to look for (`ok` lists programs that compile, an empty value lists
//! any). `PSXRS_SHADER_INSPECT_COUNT` bounds the listings (default 2), and
//! `PSXRS_SHADER_INSPECT_STAGE` (`pixel`, `vertex`, `compute`) narrows them, as does
//! `PSXRS_SHADER_INSPECT_MNEMONIC` (programs with that instruction) and
//! `PSXRS_SHADER_INSPECT_HASH` (hex digits found in the program's 16-digit hash). The
//! listings go to `target/shader-inspect.txt`; they are game-derived and never committed.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::fmt::Write as _;
use std::path::Path;

use shader::{Generation, compile, disassemble};

fn listing(out: &mut String, code: &[u8]) {
    let instructions = match disassemble(Generation::Gfx7, code) {
        Ok(instructions) => instructions,
        Err(error) => {
            // Show what decodes before the stop, then the raw dwords around it.
            writeln!(out, "  undecoded: {error}").expect("write");
            let shader::Error::Decode { offset, .. } = error else {
                return;
            };
            let dwords: Vec<String> = code[offset.saturating_sub(16)..]
                .as_chunks::<4>()
                .0
                .iter()
                .take(16)
                .map(|word| format!("{:08x}", u32::from_le_bytes(*word)))
                .collect();
            writeln!(
                out,
                "  dwords from 0x{:x}: {}",
                offset - 16,
                dwords.join(" ")
            )
            .expect("write");
            disassemble(Generation::Gfx7, &code[..offset]).unwrap_or_default()
        }
    };
    for instruction in instructions {
        let sources: Vec<String> = instruction
            .sources
            .iter()
            .filter(|source| **source != shader::Operand::None)
            .map(|source| format!("{source:?}"))
            .collect();
        writeln!(
            out,
            "  {:05x} {:<24} {:?} <- {} {:?}",
            instruction.offset,
            instruction.mnemonic(),
            instruction.destination,
            sources.join(", "),
            instruction.control
        )
        .expect("write");
    }
}

/// What each discard of a translated program waits on: the value a pixel is kept for.
fn discards(program: &shader::Program) -> String {
    let mut out = String::new();
    for operation in &program.block {
        if let shader::Operation::Discard { unless } = operation {
            let kind = &program.values[unless.0 as usize].kind;
            write!(out, "; discard unless {kind:?}").expect("write");
        }
    }
    out
}

/// Whether the program has an instruction with this mnemonic (any program when none is asked).
fn uses(code: &[u8], mnemonic: Option<&str>) -> bool {
    let Some(mnemonic) = mnemonic else {
        return true;
    };
    disassemble(Generation::Gfx7, code).is_ok_and(|all| {
        all.iter()
            .any(|instruction| instruction.mnemonic() == mnemonic)
    })
}

#[test]
fn lists_programs_matching_a_compile_error_when_enabled() {
    let Some(wanted) = std::env::var_os("PSXRS_SHADER_INSPECT") else {
        return;
    };
    let wanted = wanted.to_string_lossy().into_owned();
    let limit: usize = std::env::var("PSXRS_SHADER_INSPECT_COUNT")
        .ok()
        .and_then(|count| count.parse().ok())
        .unwrap_or(2);
    let stage_wanted = std::env::var("PSXRS_SHADER_INSPECT_STAGE").ok();
    let mnemonic_wanted = std::env::var("PSXRS_SHADER_INSPECT_MNEMONIC").ok();
    let hash_wanted = std::env::var("PSXRS_SHADER_INSPECT_HASH").ok();
    let mut out = String::new();
    let mut shown = 0;
    support::dumps::distinct_programs(&mut |name, program, code| {
        let hash = format!("{:016x}", program.hash);
        if shown >= limit || hash_wanted.as_ref().is_some_and(|h| !hash.contains(h)) {
            return;
        }
        let Some(stage) = support::dumps::stage(program.kind) else {
            return;
        };
        let stage_name = format!("{stage:?}").to_lowercase();
        if stage_wanted.as_ref().is_some_and(|s| *s != stage_name) {
            return;
        }
        let verdict = match compile(&support::dumps::assumed(stage, code)) {
            Ok(compiled) => format!("ok{}", discards(&compiled.ir)),
            Err(error) => error.to_string(),
        };
        if !verdict.contains(&wanted) || !uses(code, mnemonic_wanted.as_deref()) {
            return;
        }
        shown += 1;
        let short = name.rsplit(['\\', '/']).next().unwrap_or(name);
        writeln!(
            out,
            "== {stage_name} hash {:016x} bytes {} in {short}\n   {verdict}",
            program.hash, program.code_bytes
        )
        .expect("write");
        listing(&mut out, code);
    });
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shader-inspect.txt");
    std::fs::write(&path, &out).expect("write listing");
    println!("{shown} listings written to {}", path.display());
}
