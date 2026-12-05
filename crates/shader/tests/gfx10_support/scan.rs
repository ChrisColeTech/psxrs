//! What `gfx10_scan_dumps` counts, and its report.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use shader::Error;
use shader::gfx10::WaveSize;

use super::llvm;
use super::title::Named;

/// Uses and the programs (indices) that have the form.
pub type Counts = BTreeMap<String, (usize, BTreeSet<usize>)>;

#[derive(Default)]
pub struct Scan {
    pub programs: BTreeMap<&'static str, usize>,
    pub waves: BTreeMap<String, usize>,
    pub instructions: BTreeMap<&'static str, usize>,
    /// Programs with no instruction left without a rule.
    pub covered: BTreeMap<&'static str, usize>,
    pub missing: BTreeMap<&'static str, Counts>,
    /// A sample of each form the decoder refuses, for LLVM to name.
    pub samples: BTreeMap<String, (WaveSize, Vec<u8>)>,
    /// Where these lengths and LLVM's or the decoder's differ.
    pub disagreements: Vec<String>,
    pub checked: usize,
    /// One line per program (`row`), for `shader-gfx10-programs.tsv`.
    pub rows: Vec<(usize, String)>,
}

/// An error's reason without the word offset, which differs from program to program.
pub fn reason(error: &Error) -> String {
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

/// `COMPUTE_PGM_RSRC2` and the first `COMPUTE_NUM_THREAD` register.
const COMPUTE_RESOURCES: u32 = 0x213;
const COMPUTE_GROUP_SIZE: u32 = 0x207;

/// A program's line: its hash, stage, wave, compute resource register (0 for other stages),
/// threads in a group and the forms it has no rule for, which says what each rule unblocks.
pub fn row(named: &Named, stage: &str, found: &[String]) -> String {
    let shader = &named.program.shader;
    let register = |index| {
        let found = shader
            .shader
            .iter()
            .find(|register| register.index == index);
        found.map_or(0, |register| register.value)
    };
    let threads: u32 = (0..3)
        .map(|axis| register(COMPUTE_GROUP_SIZE + axis))
        .product();
    let mut forms: Vec<&str> = found.iter().map(|key| key.as_str()).collect();
    forms.sort_unstable();
    forms.dedup();
    format!(
        "{:08x}\t{stage}\t{:?}\t{:08x}\t{threads}\t{}",
        named.program.hash,
        shader.wave,
        register(COMPUTE_RESOURCES),
        forms.join("\t")
    )
}

/// LLVM's name for one sample: its first word, with `_e64`, `_sdwa` and `_dpp` kept.
fn name(wave: WaveSize, bytes: &[u8]) -> String {
    let listing = llvm::disassemble(wave, bytes);
    let text = listing.lines.first().map(|line| line.text.clone());
    let name = text.unwrap_or_else(|| "(LLVM: not decoded)".into());
    name.split_whitespace().next().unwrap_or("?").to_owned()
}

/// LLVM's name for each sample's form, in parallel.
fn names(scan: &Scan) -> BTreeMap<String, String> {
    let samples: Vec<_> = scan.samples.iter().collect();
    let parts = std::thread::available_parallelism().map_or(8, usize::from);
    let size = samples.len().div_ceil(parts).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = samples
            .chunks(size)
            .map(|chunk| {
                scope.spawn(move || {
                    let named = chunk
                        .iter()
                        .map(|(key, (wave, bytes))| ((*key).clone(), name(*wave, bytes)));
                    named.collect::<Vec<_>>()
                })
            })
            .collect();
        let joined = handles.into_iter();
        joined
            .flat_map(|handle| handle.join().expect("a part"))
            .collect()
    })
}

pub fn report(scan: &Scan) -> String {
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
