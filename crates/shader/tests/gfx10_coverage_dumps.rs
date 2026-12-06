//! Opt-in: how many of a PS5 title's programs compile to a module `spirv-val` accepts, by
//! stage, and the first thing that stops each of the others. Set `PSXRS_GFX10_TITLE` to the
//! extracted title folder. `PSXRS_EVIDENCE=1` also writes the summary under
//! `docs/waves/evidence/`.
//!
//! Offline there is no draw: the user data is all zeros, as many words as each program
//! declares. The entry state otherwise comes from its register tables. No T# is checked
//! against the shape its instruction addresses.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use gfx10_support::title::{self, Named};
use shader::{AgcStage, BufferShape, Error, compile, compile_dispatch, fetch_plan};

#[derive(Default)]
struct Stage {
    programs: usize,
    passed: usize,
    /// The first blocker, to the programs it stops.
    blockers: BTreeMap<String, Vec<String>>,
}

fn blocker(error: &Error) -> String {
    match error {
        // Without the word offset, which differs from program to program.
        Error::Decode { field, reason, .. } => {
            let subject = reason.split(" (word ").next().unwrap_or(reason);
            format!("{subject} [{field}]")
        }
        other => other.to_string(),
    }
}

const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Compiles and validates one program. The error is the reason it does not compile.
/// `need_check` gets the programs that compile only with a dispatch check, and `fingerprint`
/// (FNV-1a) every other module's words. Every module is validated.
fn translate(
    named: &Named,
    rejected: &mut Vec<String>,
    need_check: &mut Vec<String>,
    fingerprint: &mut u64,
) -> Result<(), Error> {
    let count = named.program.user_data_count()?;
    // `PSXRS_GFX10_USER`: a live draw's user words, in hex, separated by spaces (a live stop's
    // own words, so the blocks they reach are translated), zeros after them.
    let mut user = vec![0; count];
    if let Ok(words) = std::env::var("PSXRS_GFX10_USER") {
        let words = words
            .split_whitespace()
            .map(|word| u32::from_str_radix(word, 16));
        for (slot, word) in user.iter_mut().zip(words) {
            *slot = word.expect("hex user words");
        }
    }
    let mut binary = named.program.binary(user)?;
    binary.registers.assume_2d_images = true;
    // More than one, so that a layer the program exports is translated.
    binary.registers.target_layers = Some(6);
    // Triangles, a pixel at a time: what a pixel program's ancillary input reports.
    binary.registers.primitive_class = Some(2);
    binary.registers.per_sample = Some(false);
    // `gfx10_fetch_dumps` compiles and validates the other shapes.
    let float = BufferShape::of([0, 16 << 16, 1, 77 << 12 | 0xfac])?;
    binary.registers.buffer_shapes = vec![float; fetch_plan(&binary)?.loads()];
    let compiled = match compile(&binary) {
        Err(error @ Error::Dispatch(_)) => {
            let module = compile_dispatch(&binary).map_err(|_| error)?;
            // Validated, though only a checked dispatch runs them.
            if let Some(Err(message)) = support::validate(module.words_to_validate()) {
                rejected.push(format!("{}: {message}", named.name));
            }
            need_check.push(named.name.clone());
            return Err(Error::Dispatch("needs a dispatch check".into()));
        }
        compiled => compiled?,
    };
    for word in &compiled.spirv {
        *fingerprint = (*fingerprint ^ u64::from(*word)).wrapping_mul(FNV_PRIME);
    }
    match support::validate(&compiled.spirv) {
        Some(Ok(())) => {}
        Some(Err(message)) => rejected.push(format!("{}: {message}", named.name)),
        None => panic!("spirv-val is required for the coverage run"),
    }
    Ok(())
}

#[test]
fn coverage_of_the_title() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let mut programs = title::programs(&folder);
    // `PSXRS_GFX10_ONLY`: only these programs, by name, separated by commas.
    if let Ok(only) = std::env::var("PSXRS_GFX10_ONLY") {
        programs.retain(|named| only.split(',').any(|name| name == named.name));
    }
    let mut stages: BTreeMap<&str, Stage> = BTreeMap::new();
    let mut rejected = Vec::new();
    let mut need_check = Vec::new();
    let mut fingerprint = FNV_START;
    for named in &programs {
        let stage = match named.program.shader.stage {
            AgcStage::Pixel => "pixel",
            AgcStage::Geometry => "vertex",
            AgcStage::Compute => "compute",
        };
        let counts = stages.entry(stage).or_default();
        counts.programs += 1;
        match translate(named, &mut rejected, &mut need_check, &mut fingerprint) {
            Ok(()) => {
                counts.passed += 1;
                println!("{}: compiles ({stage})", named.name);
            }
            Err(error) => {
                println!("{}: {error}", named.name);
                let names = counts.blockers.entry(blocker(&error)).or_default();
                names.push(named.name.clone());
            }
        }
    }
    let mut out = String::new();
    let passed: usize = stages.values().map(|stage| stage.passed).sum();
    writeln!(
        out,
        "W-RDNA coverage. PSXRS_GFX10_TITLE=<title folder> cargo test -p shader --test \
         gfx10_coverage_dumps -- --nocapture\n\
         Assumed: zero user data, no T# checked against the shape its instruction \
         addresses, V#s of four 32-bit floats, and targets with six layers.\n\
         compile and pass spirv-val: {} of {}; rejected modules: {}\n\
         compile only with a dispatch check (spirv-val run on them too): {}\n\
         fingerprint of the modules that pass: {fingerprint:016x}",
        passed - rejected.len(),
        programs.len(),
        rejected.len(),
        need_check.len()
    )
    .expect("write");
    for (name, stage) in &stages {
        writeln!(
            out,
            "{name}: {} of {} compile; first blockers:",
            stage.passed, stage.programs
        )
        .expect("write");
        for (what, names) in &stage.blockers {
            writeln!(out, "{:>6}  {what}", names.len()).expect("write");
        }
    }
    println!("{out}");
    if std::env::var_os("PSXRS_EVIDENCE").is_some() {
        let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/waves/evidence/rdna-shader-coverage.txt");
        std::fs::write(evidence, out).expect("write evidence");
    }
    assert!(!programs.is_empty());
    assert!(rejected.is_empty(), "{}", rejected.join("\n"));
}
