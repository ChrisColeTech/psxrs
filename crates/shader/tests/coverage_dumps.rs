//! Coverage of the real programs: how many of the distinct programs in the dumps compile to a
//! module `spirv-val` accepts, and what stops the others. Opt-in through `PSXRS_SHADER_CENSUS`;
//! `PSXRS_EVIDENCE=1` also writes the summary under `docs/waves/evidence/`.
//!
//! Offline there is no draw call, so the registers are assumed and the assumption is printed:
//! sixteen zero user-data words and `SPI_PS_INPUT_ENA` with only the perspective-center pair.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use shader::{
    Error, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile, disassemble,
    find_programs, has_translation,
};

const USER_DATA_WORDS: usize = 16;
const PERSPECTIVE_CENTER: u32 = 1 << 1;
const BLOCKERS_SHOWN: usize = 30;

#[derive(Default)]
struct Coverage {
    programs: u64,
    other_stage: u64,
    compiled: u64,
    validated: u64,
    invalid: Vec<String>,
    instructions: u64,
    instructions_with_rule: u64,
    /// The first thing that stopped a program, to the number of programs it stopped.
    blockers: BTreeMap<String, u64>,
    seen: BTreeSet<(u64, u32, usize)>,
}

fn blocker(error: &Error) -> String {
    match error {
        Error::Decode { field, reason, .. } => {
            let subject = reason.split(':').next().unwrap_or(reason);
            format!("{subject} [{field}]")
        }
        Error::Spirv(reason) => {
            let digits = |c: char| c.is_ascii_digit();
            format!("backend: {}", reason.replace(digits, "#"))
        }
        other => other.to_string(),
    }
}

impl Coverage {
    fn add(&mut self, bytes: &[u8]) {
        for program in find_programs(bytes) {
            let Some(start) = program.code_offset else {
                continue;
            };
            if !self
                .seen
                .insert((program.hash, program.crc32, program.code_bytes))
            {
                continue;
            }
            self.programs += 1;
            let code = &bytes[start..start + program.code_bytes];
            if let Ok(instructions) = disassemble(Generation::Gfx7, code) {
                self.instructions += instructions.len() as u64;
                self.instructions_with_rule +=
                    instructions.iter().filter(|i| has_translation(i)).count() as u64;
            }
            // The record's type field: 0 pixel, 1 vertex, 4 compute (docs/waves/X7.md census).
            let stage = match program.kind {
                0 => ShaderStage::Pixel,
                1 => ShaderStage::Vertex,
                4 => ShaderStage::Compute,
                _ => {
                    self.other_stage += 1;
                    continue;
                }
            };
            let binary = ShaderBinary {
                generation: Generation::Gfx7,
                stage,
                code: code.to_vec(),
                registers: ShaderRegisters::graphics(vec![0; USER_DATA_WORDS], PERSPECTIVE_CENTER),
            };
            match compile(&binary) {
                Ok(compiled) => {
                    self.compiled += 1;
                    match support::validate(&compiled.spirv) {
                        Some(Ok(())) => self.validated += 1,
                        Some(Err(message)) => self.invalid.push(message),
                        None => panic!("spirv-val is required for the coverage run"),
                    }
                }
                Err(error) => *self.blockers.entry(blocker(&error)).or_default() += 1,
            }
        }
    }
}

#[test]
fn coverage_of_every_distinct_program_in_the_dumps_when_enabled() {
    let Some(titles) = support::dumps::titles() else {
        return;
    };
    let mut coverage = Coverage::default();
    let mut skipped = Vec::new();
    for title in &titles {
        support::dumps::walk(title, &mut skipped, &mut |_, bytes| coverage.add(bytes));
    }
    let mut out = String::new();
    let share = |part: u64, whole: u64| 100.0 * part as f64 / whole.max(1) as f64;
    writeln!(
        out,
        "W-X7 shader coverage. PSXRS_SHADER_CENSUS=<dumps> cargo test --release -p shader \
         --test coverage_dumps -- --nocapture\nassumed registers: {USER_DATA_WORDS} zero \
         user-data words, SPI_PS_INPUT_ENA = perspective center only\n\
         distinct programs {}; other stages (not pixel, vertex or compute) {}\n\
         compile and pass spirv-val: {} ({:.1}%); compiled but invalid: {}\n\
         instructions {}; with a translation rule {} ({:.1}%)",
        coverage.programs,
        coverage.other_stage,
        coverage.validated,
        share(coverage.validated, coverage.programs),
        coverage.invalid.len(),
        coverage.instructions,
        coverage.instructions_with_rule,
        share(coverage.instructions_with_rule, coverage.instructions),
    )
    .expect("write");
    let mut blockers: Vec<_> = coverage.blockers.iter().collect();
    blockers.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    writeln!(out, "first blocker per program ({} kinds):", blockers.len()).expect("write");
    for (what, programs) in blockers.iter().take(BLOCKERS_SHOWN) {
        writeln!(out, "{programs:>6}  {what}").expect("write");
    }
    for message in coverage.invalid.iter().take(5) {
        writeln!(out, "invalid: {}", message.lines().next().unwrap_or("")).expect("write");
    }
    println!("{out}");
    if std::env::var_os("PSXRS_EVIDENCE").is_some() {
        let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/waves/evidence/x7-shader-coverage.txt");
        std::fs::write(evidence, out).expect("write evidence");
    }
    assert!(
        coverage.invalid.is_empty(),
        "an emitted module failed spirv-val"
    );
}
