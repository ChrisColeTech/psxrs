//! Coverage of the real programs: how many of the distinct programs in the dumps compile to a
//! module `spirv-val` accepts, and what stops the others. Opt-in through `PSXRS_SHADER_CENSUS`;
//! `PSXRS_EVIDENCE=1` also writes the summary under `docs/waves/evidence/`;
//! `PSXRS_REFUSED_LIST` names a file for each refused program and its first blocker.
//!
//! Offline there is no draw call, so the registers are assumed and the assumption is printed
//! (`support::dumps::ASSUMPTION`).

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use shader::natural_loops;
use shader::{
    Error, Generation, ShaderStage, compile, compile_dispatch, disassemble, has_translation,
};

const BLOCKERS_SHOWN: usize = 40;

#[derive(Default)]
struct Coverage {
    programs: u64,
    other_stage: u64,
    validated: BTreeMap<&'static str, u64>,
    /// Refused by `compile`, and compiled by `compile_dispatch`. Nothing validates these:
    /// only a checked dispatch can have their words.
    need_check: u64,
    by_stage: BTreeMap<&'static str, u64>,
    invalid: Vec<String>,
    instructions: u64,
    instructions_with_rule: u64,
    /// The first thing that stopped a program, to the number of programs it stopped.
    blockers: BTreeMap<String, u64>,
    /// Programs with a backward branch by the shape of their loops: how many, and how many
    /// of those compile and validate.
    loop_shapes: BTreeMap<String, (u64, u64)>,
    loops: u64,
    /// Time spent in `compile` and in `spirv-val`, and the slowest compile with its code size.
    compiling: Duration,
    validating: Duration,
    slowest: (Duration, usize),
    /// FNV-1a over every module's words, in order: it changes when any module does.
    fingerprint: u64,
    /// Each module that compiles, a line each: where its program was found, the stage, the
    /// hash in the program's record, and the module's own fingerprint.
    modules: String,
    /// Each program that does not compile, a line each: where it was found, the stage, the
    /// hash in its record, and its first blocker.
    refused: String,
}

const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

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

fn stage_name(stage: ShaderStage) -> &'static str {
    match stage {
        ShaderStage::Pixel => "pixel",
        ShaderStage::Vertex => "vertex",
        ShaderStage::Compute => "compute",
        ShaderStage::Mesh => "mesh",
    }
}

impl Coverage {
    fn add(&mut self, name: &str, (kind, hash): (u8, u64), code: &[u8]) {
        self.programs += 1;
        if let Ok(instructions) = disassemble(Generation::Gfx7, code) {
            self.instructions += instructions.len() as u64;
            self.instructions_with_rule +=
                instructions.iter().filter(|i| has_translation(i)).count() as u64;
        }
        let Some(stage) = support::dumps::stage(kind) else {
            self.other_stage += 1;
            return;
        };
        *self.by_stage.entry(stage_name(stage)).or_default() += 1;
        // The shape of the loops of the pixel, vertex and compute programs that have any.
        let shape = match disassemble(Generation::Gfx7, code)
            .as_deref()
            .map(natural_loops)
        {
            Ok(Ok(0)) | Err(_) => None,
            Ok(Ok(loops)) => {
                self.loops += loops as u64;
                Some("reducible, single entry".to_owned())
            }
            Ok(Err(refusal)) => Some(refusal.reason.to_owned()),
        };
        if let Some(shape) = &shape {
            self.loop_shapes.entry(shape.clone()).or_default().0 += 1;
        }
        let binary = support::dumps::assumed(stage, code);
        let started = Instant::now();
        let compiled = compile(&binary);
        let compiling = started.elapsed();
        self.compiling += compiling;
        self.slowest = self.slowest.max((compiling, code.len()));
        let mut module = FNV_START;
        for word in compiled.iter().flat_map(|compiled| &compiled.spirv) {
            self.fingerprint = (self.fingerprint ^ u64::from(*word)).wrapping_mul(FNV_PRIME);
            module = (module ^ u64::from(*word)).wrapping_mul(FNV_PRIME);
        }
        if compiled.is_ok() {
            let stage = stage_name(stage);
            writeln!(self.modules, "{name}\t{stage}\t{hash:016x}\t{module:016x}").expect("write");
        }
        let started = Instant::now();
        let validated = compiled.as_ref().ok().map(|c| support::validate(&c.spirv));
        self.validating += started.elapsed();
        match compiled {
            Ok(_) => match validated.flatten() {
                Some(Ok(())) => {
                    *self.validated.entry(stage_name(stage)).or_default() += 1;
                    if let Some(shape) = shape {
                        self.loop_shapes.entry(shape).or_default().1 += 1;
                    }
                }
                Some(Err(message)) => self.invalid.push(message),
                None => panic!("spirv-val is required for the coverage run"),
            },
            Err(error) => {
                if matches!(error, Error::Dispatch(_)) && compile_dispatch(&binary).is_ok() {
                    println!("compiles with a dispatch check: {name} {hash:016x}");
                    self.need_check += 1;
                }
                let first = blocker(&error);
                let stage = stage_name(stage);
                writeln!(self.refused, "{name}\t{stage}\t{hash:016x}\t{first}").expect("write");
                *self.blockers.entry(first).or_default() += 1;
            }
        }
    }
}

#[test]
fn coverage_of_every_distinct_program_in_the_dumps_when_enabled() {
    let mut coverage = Coverage {
        fingerprint: FNV_START,
        ..Coverage::default()
    };
    support::dumps::distinct_programs(&mut |name, program, code| {
        coverage.add(name, (program.kind, program.hash), code);
    });
    if coverage.programs == 0 {
        return;
    }
    let mut out = String::new();
    let share = |part: u64, whole: u64| 100.0 * part as f64 / whole.max(1) as f64;
    let validated: u64 = coverage.validated.values().sum();
    writeln!(
        out,
        "W-X7 shader coverage. PSXRS_SHADER_CENSUS=<dumps> cargo test --release -p shader \
         --test coverage_dumps -- --nocapture\n{}\n\
         distinct programs {}; other stages (not pixel, vertex or compute) {}\n\
         compile and pass spirv-val: {validated} ({:.1}%); compiled but invalid: {}\n\
         compile only with a dispatch check, not validated: {}\n\
         instructions {}; with a translation rule {} ({:.1}%)",
        support::dumps::ASSUMPTION,
        coverage.programs,
        coverage.other_stage,
        share(validated, coverage.programs),
        coverage.invalid.len(),
        coverage.need_check,
        coverage.instructions,
        coverage.instructions_with_rule,
        share(coverage.instructions_with_rule, coverage.instructions),
    )
    .expect("write");
    for (stage, programs) in &coverage.by_stage {
        let passed = coverage.validated.get(stage).copied().unwrap_or(0);
        writeln!(out, "  {stage}: {passed} of {programs}").expect("write");
    }
    let looping: u64 = coverage.loop_shapes.values().map(|counts| counts.0).sum();
    writeln!(
        out,
        "programs with a backward branch: {looping} ({} loops in the translated shapes)",
        coverage.loops
    )
    .expect("write");
    for (shape, (programs, passed)) in &coverage.loop_shapes {
        writeln!(out, "{programs:>6}  {shape}; {passed} compile and pass").expect("write");
    }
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
    println!("fingerprint of all modules: {:016x}", coverage.fingerprint);
    // Two of these lists show which modules a change of a rule changes.
    if let Some(list) = std::env::var_os("PSXRS_MODULE_LIST") {
        std::fs::write(list, &coverage.modules).expect("write the module list");
    }
    // The refused programs by name and hash, for a per-title exposure report (W-X7, R1).
    if let Some(list) = std::env::var_os("PSXRS_REFUSED_LIST") {
        std::fs::write(list, &coverage.refused).expect("write the refused list");
    }
    // Timings vary from run to run, so they are printed and kept out of the evidence file.
    println!(
        "time: compile {:.1?}, spirv-val {:.1?}; slowest compile {:.1?} ({} bytes of code)",
        coverage.compiling, coverage.validating, coverage.slowest.0, coverage.slowest.1
    );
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
