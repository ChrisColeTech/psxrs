//! Opt-in: the image instructions of a PS5 title's compute programs that compile for a
//! dispatch, to pick programs for device runs. Set `PSXRS_GFX10_TITLE` to the extracted title
//! folder. Writes `target/shader-gfx10-image-programs.tsv` (name, hash, user words, the image
//! forms: counts and forms only, no title code) and prints how many programs use each form.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use gfx10_support::text;
use gfx10_support::title;
use shader::gfx10::WaveSize;
use shader::{AgcStage, compile_dispatch, disassemble_gfx10};

/// An image instruction's form: its mnemonic and everything after the registers.
fn form(line: &str) -> Option<String> {
    let mnemonic = line.split_whitespace().next()?;
    if !mnemonic.starts_with("image_") {
        return None;
    }
    let flags = line.split_once(" dmask:").map_or("", |(_, rest)| rest);
    Some(format!("{mnemonic} dmask:{flags}"))
}

#[test]
fn survey_the_titles_dispatchable_image_programs() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let mut table = String::new();
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    let mut programs = 0;
    for named in title::programs(&folder) {
        if named.program.shader.stage != AgcStage::Compute {
            continue;
        }
        let Ok(count) = named.program.user_data_count() else {
            continue;
        };
        let Ok(mut binary) = named.program.binary(vec![0; count]) else {
            continue;
        };
        binary.registers.assume_2d_images = true;
        if compile_dispatch(&binary).is_err() {
            continue;
        }
        let wave = match binary.registers.wave_size {
            32 => WaveSize::Wave32,
            _ => WaveSize::Wave64,
        };
        let decoded = disassemble_gfx10(wave, &binary.code).expect("decodes");
        let forms: BTreeSet<String> = decoded
            .iter()
            .filter_map(|instruction| form(&text::print(instruction)))
            .collect();
        if forms.is_empty() {
            continue;
        }
        programs += 1;
        for found in &forms {
            *uses.entry(found.clone()).or_default() += 1;
        }
        let forms: Vec<String> = forms.into_iter().collect();
        let hash = named.program.hash;
        let line = format!("{}\t{hash:08x}\t{count}\t{}", named.name, forms.join("; "));
        writeln!(table, "{line}").expect("write");
    }
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let path = target.join("shader-gfx10-image-programs.tsv");
    std::fs::write(&path, table).expect("write the table");
    println!("{programs} dispatchable compute programs with an image instruction");
    let mut sorted: Vec<(String, usize)> = uses.into_iter().collect();
    sorted.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (found, count) in sorted {
        println!("{count:>6}  {found}");
    }
    println!("written to {}", path.display());
}
