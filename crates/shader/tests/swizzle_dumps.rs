//! How the real programs use `ds_swizzle_b32`: the patterns in its offset field and what reads
//! each result. Opt-in through `PSXRS_SHADER_CENSUS`; `PSXRS_EVIDENCE=1` writes the summary
//! under `docs/waves/evidence/`. Programs are decoded with the crate's decoder and scanned in
//! address order (branches are not followed).

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use shader::{Class, Control, Generation, Instruction, Operand, disassemble};

const SWIZZLE: &str = "ds_swizzle_b32";

/// The index of the instruction before `index` that last wrote vector register `register`.
fn writer(instructions: &[Instruction], index: usize, register: u8) -> Option<usize> {
    instructions[..index]
        .iter()
        .rposition(|candidate| candidate.destination == Operand::Vgpr(register))
}

fn pattern(instruction: &Instruction) -> u16 {
    match instruction.control {
        Control::Immediate(offset) => offset,
        _ => 0,
    }
}

/// A pattern as text: the four lanes a quad permute reads, or the three masks of the other
/// mode.
fn pattern_text(offset: u16) -> String {
    if offset & 0x8000 != 0 {
        let lane = |index: u16| (offset >> (2 * index)) & 3;
        let rest = offset & 0x7f00;
        format!(
            "0x{offset:04x} quad lanes {},{},{},{} (other bits 0x{rest:04x})",
            lane(0),
            lane(1),
            lane(2),
            lane(3)
        )
    } else {
        format!(
            "0x{offset:04x} masks and 0x{:02x} or 0x{:02x} xor 0x{:02x}",
            offset & 0x1f,
            (offset >> 5) & 0x1f,
            (offset >> 10) & 0x1f
        )
    }
}

/// What one operand of a consumer is, relative to the swizzle at `index`.
fn operand_text(instructions: &[Instruction], at: usize, index: usize, operand: Operand) -> String {
    let swizzle = &instructions[index];
    let Operand::Vgpr(register) = operand else {
        return match operand {
            Operand::Constant(_) => "constant".to_owned(),
            Operand::None => String::new(),
            _ => "scalar".to_owned(),
        };
    };
    let Some(made) = writer(instructions, at, register) else {
        return "an input".to_owned();
    };
    if made == index {
        return format!("swizzle 0x{:04x}", pattern(swizzle));
    }
    let other = &instructions[made];
    if other.mnemonic() != SWIZZLE {
        return "other".to_owned();
    }
    let source_of = |position: usize| match instructions[position].sources[0] {
        Operand::Vgpr(source) => Some((source, writer(instructions, position, source))),
        _ => None,
    };
    let same = source_of(made) == source_of(index);
    let whose = if same {
        "same source"
    } else {
        "another source"
    };
    format!("swizzle 0x{:04x} of {whose}", pattern(other))
}

/// Whether an instruction writes vector register `register`. An image or buffer load fills
/// up to four registers from its destination on; all four are counted as written.
fn overwrites(instruction: &Instruction, register: u8) -> bool {
    let Operand::Vgpr(first) = instruction.destination else {
        return false;
    };
    let loads = matches!(instruction.class, Class::Mimg | Class::Mubuf | Class::Mtbuf);
    let count = if loads { 4 } else { 1 };
    (first..first.saturating_add(count)).contains(&register)
}

/// The instructions that read the result of the swizzle at `index` before it is overwritten.
fn consumers(instructions: &[Instruction], index: usize) -> Vec<String> {
    let Operand::Vgpr(result) = instructions[index].destination else {
        return vec!["no vector destination".to_owned()];
    };
    let mut found = Vec::new();
    for (at, reader) in instructions.iter().enumerate().skip(index + 1) {
        // A data-share instruction reads its address register only; the two data fields of
        // the encoding are not registers a swizzle uses.
        let sources = match reader.class {
            Class::Ds => &reader.sources[..1],
            _ => &reader.sources[..],
        };
        if sources.contains(&Operand::Vgpr(result)) {
            let operands: Vec<String> = sources
                .iter()
                .map(|operand| operand_text(instructions, at, index, *operand))
                .filter(|text| !text.is_empty())
                .collect();
            found.push(format!("{}({})", reader.mnemonic(), operands.join(", ")));
        }
        if overwrites(reader, result) {
            break;
        }
    }
    if found.is_empty() {
        found.push("never read".to_owned());
    }
    found
}

/// Whether an instruction reads vector register `register`. An image instruction reads a
/// run of registers from its address on (derivatives, then coordinates): nine are counted.
fn reads(instruction: &Instruction, register: u8) -> bool {
    match (instruction.class, instruction.sources[0]) {
        (Class::Ds, first) => first == Operand::Vgpr(register),
        (Class::Mimg, Operand::Vgpr(first)) => (first..first.saturating_add(9)).contains(&register),
        _ => instruction.sources.contains(&Operand::Vgpr(register)),
    }
}

/// What reads the difference: the readers of the destination of the `v_sub_f32` that takes
/// the swizzle at `index`, until that register is overwritten.
fn fed(instructions: &[Instruction], index: usize) -> Vec<String> {
    let Operand::Vgpr(result) = instructions[index].destination else {
        return Vec::new();
    };
    let later = || instructions.iter().enumerate().skip(index + 1);
    let Some((at, Operand::Vgpr(difference))) = later()
        .find(|(_, reader)| reads(reader, result))
        .map(|(at, reader)| (at, reader.destination))
    else {
        return Vec::new();
    };
    let mut found = BTreeSet::new();
    for reader in &instructions[at + 1..] {
        if reads(reader, difference) {
            found.insert(reader.mnemonic());
        }
        if overwrites(reader, difference) {
            break;
        }
    }
    if found.is_empty() {
        found.insert("never read".to_owned());
    }
    found.into_iter().collect()
}

fn table(out: &mut String, title: &str, rows: &BTreeMap<String, u64>) {
    let mut sorted: Vec<_> = rows.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    writeln!(out, "{title} ({} kinds):", sorted.len()).expect("write");
    for (what, count) in sorted {
        writeln!(out, "{count:>6}  {what}").expect("write");
    }
}

#[test]
fn census_of_swizzle_patterns_and_their_readers_when_enabled() {
    let (mut patterns, mut readers) = (BTreeMap::new(), BTreeMap::new());
    let mut stages: BTreeMap<String, u64> = BTreeMap::new();
    let mut sets: BTreeMap<String, u64> = BTreeMap::new();
    let mut feeds: BTreeMap<String, u64> = BTreeMap::new();
    let (mut programs, mut uses) = (0_u64, 0_u64);
    support::dumps::distinct_programs(&mut |_, program, code| {
        programs += 1;
        let Ok(instructions) = disassemble(Generation::Gfx7, code) else {
            return;
        };
        let mut seen = BTreeSet::new();
        for (index, instruction) in instructions.iter().enumerate() {
            if instruction.class != Class::Ds || instruction.mnemonic() != SWIZZLE {
                continue;
            }
            uses += 1;
            seen.insert(pattern(instruction));
            *patterns
                .entry(pattern_text(pattern(instruction)))
                .or_default() += 1;
            for reader in consumers(&instructions, index) {
                let text = format!("0x{:04x} read by {reader}", pattern(instruction));
                *readers.entry(text).or_default() += 1;
            }
            // One difference per broadcast of the right or the lower lane.
            if pattern(instruction) != 0x8000 {
                for reader in fed(&instructions, index) {
                    *feeds.entry(reader).or_default() += 1;
                }
            }
        }
        if seen.is_empty() {
            return;
        }
        let stage = support::dumps::stage(program.kind)
            .map_or_else(|| format!("type {}", program.kind), |s| format!("{s:?}"));
        *stages.entry(stage).or_default() += 1;
        let set: Vec<String> = seen.iter().map(|p| format!("0x{p:04x}")).collect();
        *sets.entry(set.join(" ")).or_default() += 1;
    });
    if programs == 0 {
        return;
    }
    let mut out = String::new();
    let with: u64 = stages.values().sum();
    writeln!(
        out,
        "W-X7 ds_swizzle_b32 census. PSXRS_SHADER_CENSUS=<dumps> cargo test --release -p shader \
         --test swizzle_dumps -- --nocapture\ndistinct programs {programs}; with {SWIZZLE}: \
         {with}; uses {uses}"
    )
    .expect("write");
    table(&mut out, "programs by stage", &stages);
    table(&mut out, "uses by pattern", &patterns);
    table(&mut out, "programs by the set of patterns they use", &sets);
    table(&mut out, "readers of each result", &readers);
    table(
        &mut out,
        "what reads each difference, by instruction",
        &feeds,
    );
    println!("{out}");
    if std::env::var_os("PSXRS_EVIDENCE").is_some() {
        let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/waves/evidence/x7-swizzle-census.txt");
        std::fs::write(evidence, out).expect("write evidence");
    }
}
