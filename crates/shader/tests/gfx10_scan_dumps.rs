//! Opt-in: the static scan of a PS5 title's programs, every instruction of every program, for
//! the forms that have no rule. Set `PSXRS_GFX10_TITLE` to the extracted title folder (GTA VI's
//! layout or Tetris's). `gfx10_coverage_dumps` says which programs compile.
//!
//! Each instruction is cut from its program by its encoding's length (`lengths`), then decoded
//! alone. It has a rule when it decodes, lowers (`lower_gfx10`) and the translator has a rule
//! for the lowered record (`has_translation`). Otherwise it is counted under its form and the
//! first reason. `llvm-mc` (`gfx10_support::llvm`) names one sample of each form this decoder
//! refuses, and checks the lengths on every 400th program. Counts only: no operand of any
//! program is printed.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use gfx10_support::title::{self, Named};
use gfx10_support::{lengths, llvm};
use shader::gfx10::{Control, Encoding, Instruction, WaveSize};
use shader::{AgcStage, Error, disassemble_gfx10, has_translation, lower_gfx10};

/// Uses and the programs (indices) that have the form.
type Counts = BTreeMap<String, (usize, BTreeSet<usize>)>;
const CHECKED_EVERY: usize = 400;

#[derive(Default)]
struct Scan {
    programs: BTreeMap<&'static str, usize>,
    waves: BTreeMap<String, usize>,
    instructions: BTreeMap<&'static str, usize>,
    /// Programs with no instruction left without a rule.
    covered: BTreeMap<&'static str, usize>,
    missing: BTreeMap<&'static str, Counts>,
    /// A sample of each form the decoder refuses, for LLVM to name.
    samples: BTreeMap<String, (WaveSize, Vec<u8>)>,
    /// Where these lengths and LLVM's or the decoder's differ.
    disagreements: Vec<String>,
    checked: usize,
}

fn stage_name(stage: AgcStage) -> &'static str {
    match stage {
        AgcStage::Compute => "compute",
        AgcStage::Pixel => "pixel",
        AgcStage::Geometry => "vertex",
    }
}

fn form(instruction: &Instruction) -> &'static str {
    match (instruction.encoding, instruction.control) {
        (_, Control::Sdwa(_)) => "_sdwa",
        (_, Control::Image(control)) if control.non_sequential => " (NSA)",
        (Encoding::Vop3, _) => "_e64",
        _ => "",
    }
}

/// An error's reason without the word offset, which differs from program to program.
fn reason(error: &Error) -> String {
    match error {
        Error::Decode { field, reason, .. } => {
            let subject = reason.split(" (word ").next().unwrap_or(reason);
            // A refused class names the whole word, which the form's key already says.
            let subject = match subject.split_once(" (0x") {
                Some((class, rest)) => {
                    format!("{class}{}", rest.split_once(')').map_or("", |r| r.1))
                }
                None => subject.to_owned(),
            };
            format!("{field}: {subject}")
        }
        other => other.to_string(),
    }
}

/// `None` when the instruction has a rule, or its name and form and why not.
fn missing(instruction: &Instruction) -> Option<String> {
    // Padding after the last `s_endpgm`, which the reader drops.
    if instruction.mnemonic() == "s_code_end" {
        return None;
    }
    let name = format!("{}{}", instruction.mnemonic(), form(instruction));
    match lower_gfx10(instruction) {
        Err(error) => Some(format!("{name}: lowering, {}", reason(&error))),
        Ok(record) if !has_translation(&record) => Some(format!("{name}: no translator rule")),
        Ok(_) => None,
    }
}

/// The program's instructions without a rule, and how many it has.
fn scan_program(name: &str, wave: WaveSize, code: &[u8], scan: &mut Scan) -> (Vec<String>, usize) {
    let words: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let (mut found, mut at, mut count) = (Vec::new(), 0, 0);
    while at < words.len() {
        count += 1;
        let (key, dwords) = match lengths::form(&words[at..]) {
            Ok(form) => form,
            Err(why) => {
                scan.disagreements
                    .push(format!("{name} word {at:#x}: {why}"));
                break;
            }
        };
        let end = (at + dwords).min(words.len());
        let bytes = &code[at * 4..end * 4];
        match disassemble_gfx10(wave, bytes).as_deref() {
            Ok([one]) if usize::from(one.dwords) == dwords => found.extend(missing(one)),
            Ok(other) => {
                let text = format!(
                    "{name} word {at:#x}: {key} is {dwords} dwords; decoder: {}",
                    other.len()
                );
                scan.disagreements.push(text);
            }
            Err(error) => {
                let key = format!("{key}: decoder, {}", reason(&error));
                scan.samples
                    .entry(key.clone())
                    .or_insert_with(|| (wave, bytes.to_vec()));
                found.push(key);
            }
        }
        at = end;
    }
    (found, count)
}

/// Checks the walk's instruction starts against LLVM's.
fn check_with_llvm(named: &Named, scan: &mut Scan) {
    let (code, wave) = (&named.program.code, named.program.shader.wave);
    let words: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    let mut ours = Vec::new();
    let mut at = 0;
    while at < words.len() {
        ours.push(at);
        match lengths::form(&words[at..]) {
            Ok((_, dwords)) => at += dwords,
            Err(_) => return,
        }
    }
    let listing = llvm::disassemble(wave, code);
    let mut theirs = Vec::new();
    let mut place = 0;
    for line in &listing.lines {
        theirs.push(place / 4);
        place += line.bytes.len();
    }
    scan.checked += 1;
    if listing.undecoded == 0 && ours != theirs {
        let first = ours
            .iter()
            .zip(&theirs)
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        let text = format!(
            "{}: LLVM's instruction {first} starts elsewhere",
            named.name
        );
        scan.disagreements.push(text);
    }
}

fn scan(programs: &[Named], first: usize) -> Scan {
    let mut scan = Scan::default();
    for (index, named) in programs.iter().enumerate() {
        let shader = &named.program.shader;
        let stage = stage_name(shader.stage);
        *scan.programs.entry(stage).or_default() += 1;
        *scan
            .waves
            .entry(format!("{stage} {:?}", shader.wave))
            .or_default() += 1;
        let code = &named.program.code;
        let (found, count) = scan_program(&named.name, shader.wave, code, &mut scan);
        if (first + index).is_multiple_of(CHECKED_EVERY) {
            check_with_llvm(named, &mut scan);
        }
        *scan.instructions.entry(stage).or_default() += count;
        if found.is_empty() {
            *scan.covered.entry(stage).or_default() += 1;
        }
        let counts = scan.missing.entry(stage).or_default();
        for key in found {
            let entry = counts.entry(key).or_default();
            entry.0 += 1;
            entry.1.insert(first + index);
        }
    }
    scan
}

/// Scans in parallel; each part's counts keep the programs' own indices.
fn scan_all(programs: &[Named]) -> Scan {
    let parts = std::thread::available_parallelism().map_or(8, usize::from);
    let size = programs.len().div_ceil(parts).max(1);
    let scans: Vec<Scan> = std::thread::scope(|scope| {
        let handles: Vec<_> = programs
            .chunks(size)
            .enumerate()
            .map(|(part, chunk)| scope.spawn(move || scan(chunk, part * size)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a part"))
            .collect()
    });
    let mut total = Scan::default();
    for part in scans {
        for (into, from) in [
            (&mut total.programs, part.programs),
            (&mut total.instructions, part.instructions),
            (&mut total.covered, part.covered),
        ] {
            from.into_iter()
                .for_each(|(key, value)| *into.entry(key).or_default() += value);
        }
        for (key, value) in part.waves {
            *total.waves.entry(key).or_default() += value;
        }
        total.samples.extend(part.samples);
        total.disagreements.extend(part.disagreements);
        total.checked += part.checked;
        for (stage, counts) in part.missing {
            let into = total.missing.entry(stage).or_default();
            for (key, (uses, indices)) in counts {
                let entry = into.entry(key).or_default();
                entry.0 += uses;
                entry.1.extend(indices);
            }
        }
    }
    total
}

/// LLVM's name for each sample's form: its first word, with `_e64`, `_sdwa` and `_dpp` kept.
fn names(scan: &Scan) -> BTreeMap<String, String> {
    let samples: Vec<_> = scan.samples.iter().collect();
    let parts = std::thread::available_parallelism().map_or(8, usize::from);
    let size = samples.len().div_ceil(parts).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = samples
            .chunks(size)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|(key, (wave, bytes))| {
                            let listing = llvm::disassemble(*wave, bytes);
                            let text = listing.lines.first().map(|line| line.text.clone());
                            let name = text.unwrap_or_else(|| "(LLVM: not decoded)".into());
                            let name = name.split_whitespace().next().unwrap_or("?").to_owned();
                            ((*key).clone(), name)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a part"))
            .collect()
    })
}

fn report(scan: &Scan) -> String {
    let named = names(scan);
    let mut out = String::new();
    let total: usize = scan.programs.values().sum();
    writeln!(
        out,
        "{total} distinct programs; lengths checked with LLVM on {} programs; {} disagreements",
        scan.checked,
        scan.disagreements.len()
    )
    .expect("write");
    writeln!(out, "by stage and wave size: {:?}", scan.waves).expect("write");
    for line in scan.disagreements.iter().take(20) {
        writeln!(out, "  disagreement: {line}").expect("write");
    }
    for (stage, programs) in &scan.programs {
        let instructions = scan.instructions.get(stage).copied().unwrap_or(0);
        let covered = scan.covered.get(stage).copied().unwrap_or(0);
        writeln!(
            out,
            "{stage}: {programs} programs, {instructions} instructions, {covered} with a rule \
             for every instruction"
        )
        .expect("write");
    }
    for (stage, counts) in &scan.missing {
        writeln!(out, "== {stage}: no rule (uses / programs)").expect("write");
        let mut rows: Vec<_> = counts.iter().collect();
        rows.sort_by_key(|(key, (uses, programs))| {
            (std::cmp::Reverse(programs.len()), *uses, *key)
        });
        for (key, (uses, programs)) in rows {
            let name = named
                .get(key)
                .map_or(String::new(), |name| format!("{name} = "));
            writeln!(out, "{uses:>8} / {:>5}  {name}{key}", programs.len()).expect("write");
        }
    }
    out
}

#[test]
fn scan_the_title() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let programs = title::programs(&folder);
    let out = report(&scan_all(&programs));
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shader-gfx10-scan.txt");
    std::fs::write(&target, &out).expect("write the scan");
    println!("{out}\nwritten to {}", target.display());
    assert!(!programs.is_empty());
}
