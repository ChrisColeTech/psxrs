//! Opt-in census of the code roots a RIP-relative `lea` adds (`analysis::taken_roots`): for each
//! source in `PSXRS_TAKEN_CENSUS` (paths separated by `;`), how many targets are new demand
//! roots, and how each one looks: at an unwind record's start, inside a record, inside a
//! decoded instruction (misaligned, so data), past the proven code, or decoding to an invalid
//! instruction before a return or jump.
#![allow(clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::Path;

use iced_x86::{Decoder, DecoderOptions, FlowControl, Mnemonic};
use loader::analysis::{cfg, demand, roots, taken_roots};
use loader::formats::address;

#[derive(Default)]
struct Tally {
    taken: usize,
    new: usize,
    fde_start: usize,
    inside_fde: usize,
    misaligned: usize,
    past_code: usize,
    invalid: usize,
}

#[test]
fn taken_roots_census_when_asked() {
    let Ok(sources) = std::env::var("PSXRS_TAKEN_CENSUS") else {
        return;
    };
    for source in sources.split(';').filter(|source| !source.is_empty()) {
        let executables = package::open_executables(Path::new(source)).expect("executables");
        for file in &executables.files {
            let tally = module(&file.path, &file.bytes, file.late);
            println!(
                "{source} {}: taken {} new {} fde-start {} inside-fde {} misaligned {} \
                 past-code {} invalid {}",
                file.path,
                tally.taken,
                tally.new,
                tally.fde_start,
                tally.inside_fde,
                tally.misaligned,
                tally.past_code,
                tally.invalid
            );
        }
    }
}

fn module(path: &str, bytes: &[u8], late: bool) -> Tally {
    let image = loader::formats::parse(path, bytes).expect("ELF");
    let strong = cfg::analyze_strong(&image, bytes, &roots::lifted(&image, late)).expect("CFG");
    let hash = hash(bytes);
    let mut seeds: BTreeSet<u64> = demand::roots(&hash).into_iter().collect();
    seeds.extend(roots::legacy_init_roots(&image, bytes));
    seeds.extend(roots::relocated_code_roots(&image));
    let start = strong.functions.first().copied().unwrap_or(0);
    let last = strong.code_extents.last_key_value();
    let end = strong
        .code_end
        .unwrap_or_else(|| last.map_or(start, |(at, size)| at + *size as u64));
    let span = if std::env::var_os("PSXRS_TAKEN_CENSUS_WHOLE").is_some() {
        0..u64::MAX
    } else {
        start..end
    };
    let taken = taken_roots::taken_code_roots(&image, bytes, &strong.code_extents, span);
    let mut tally = Tally {
        taken: taken.len(),
        ..Tally::default()
    };
    for target in taken {
        if seeds.contains(&target) || strong.functions.contains(&target) {
            continue;
        }
        tally.new += 1;
        let mut notes = Vec::new();
        if image.fdes.iter().any(|fde| fde.start == target) {
            tally.fde_start += 1;
            notes.push("fde-start");
        } else if image
            .fdes
            .iter()
            .any(|fde| fde.start < target && target < fde.start + fde.size)
        {
            tally.inside_fde += 1;
            notes.push("inside-fde");
        }
        let covering = strong.code_extents.range(..target).next_back();
        if covering.is_some_and(|(at, size)| target < at + *size as u64) {
            tally.misaligned += 1;
            notes.push("misaligned");
        }
        if target >= end {
            tally.past_code += 1;
            notes.push("past-code");
        }
        if !decodes(&image, bytes, target) {
            tally.invalid += 1;
            notes.push("invalid");
        }
        println!("  {path} {target:#x} {}", notes.join(","));
    }
    tally
}

/// Whether the bytes at `target` decode to valid instructions up to a return or a jump, 64
/// instructions at most.
fn decodes(image: &loader::model::ElfImage, bytes: &[u8], target: u64) -> bool {
    let Some(code) = address::executable_bytes(image, bytes, target) else {
        return false;
    };
    let mut decoder = Decoder::with_ip(64, code, target, DecoderOptions::NONE);
    for _ in 0..64 {
        if !decoder.can_decode() {
            return false;
        }
        let instruction = decoder.decode();
        if instruction.mnemonic() == Mnemonic::INVALID {
            return false;
        }
        if matches!(
            instruction.flow_control(),
            FlowControl::Return | FlowControl::UnconditionalBranch | FlowControl::IndirectBranch
        ) {
            return true;
        }
    }
    true
}

fn hash(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
