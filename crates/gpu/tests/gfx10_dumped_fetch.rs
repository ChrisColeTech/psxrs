#![allow(dead_code, clippy::expect_used, clippy::panic)]

//! The vertex fetch of a title's dumped draw, worked out with no device and nothing running.
//! Opt-in: `PSXRS_GFX10_TITLE=<extracted title folder>` and `PSXRS_AGC_SUBMIT=<a folder that
//! PSXRS_AGC_DUMP wrote>`, with its tables saved by `PSXRS_AGC_DUMP_MEMORY`. Everything is
//! read when the test runs.

#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;

use std::path::{Path, PathBuf};

use gfx10_support::title;
use shader::{compile, fetch_plan};

/// `SET_SH_REG` of a vertex program's ten user words.
const USER_WORDS: [u32; 2] = [0xc00a_7600, 0x8c];

fn words(path: &Path) -> Vec<u32> {
    let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    let words = bytes.as_chunks::<4>().0.iter();
    words.map(|word| u32::from_le_bytes(*word)).collect()
}

/// The saved memory ranges: each one's address and words.
fn tables(folder: &Path) -> Vec<(u64, Vec<u32>)> {
    let entries = std::fs::read_dir(folder).expect("a folder");
    let named = entries.filter_map(|entry| {
        let path = entry.expect("an entry").path();
        let name = path
            .file_stem()?
            .to_str()?
            .strip_prefix("memory-")?
            .to_owned();
        Some((u64::from_str_radix(&name, 16).ok()?, words(&path)))
    });
    named.collect()
}

/// Every load's V# is worked out, has a format and a reach, and the program compiles for them.
#[test]
fn every_formatted_load_of_the_dumped_draw_has_a_supported_shape() {
    let submit = std::env::var_os("PSXRS_AGC_SUBMIT").map(PathBuf::from);
    let (Some(submit), Some(title)) = (submit, title::folder()) else {
        println!("skipped: set PSXRS_GFX10_TITLE and PSXRS_AGC_SUBMIT");
        return;
    };
    let tables = tables(&submit);
    assert!(!tables.is_empty(), "no saved memory in {submit:?}");
    let files = std::fs::read_dir(&submit).expect("a folder");
    let buffers = files.map(|entry| entry.expect("an entry").path());
    let buffers = buffers.filter(|path| path.extension().is_some_and(|it| it == "bin"));
    let user_data = buffers.map(|path| words(&path)).find_map(|all| {
        let found = all.windows(12).find(|words| words[..2] == USER_WORDS);
        found.map(|words| words[2..].to_vec())
    });
    let user_data = user_data.expect("ten vertex user words");
    let programs = title::programs(&title);
    let vertex = programs.iter().find(|it| it.name == "sprite.shader:vertex");
    let mut binary = vertex.expect("sprite").program.binary(user_data.clone());
    let binary = binary.as_mut().expect("a binary");
    let plan = fetch_plan(binary).expect("a plan");
    let mut read = |address: u64| {
        let word = tables.iter().find_map(|(start, words)| {
            let at = address.checked_sub(*start)?;
            words.get((at / 4) as usize).copied()
        });
        println!(
            "  read {address:#x}: {}",
            word.map_or("not saved", |_| "saved")
        );
        word
    };
    let loads = plan.evaluate(&user_data, &mut read).expect("every V#");
    assert_eq!(loads.len(), plan.loads());
    for (number, load) in loads.iter().enumerate() {
        let format = load.shape.format().expect("a supported format");
        println!(
            "load {number}: {:#x} stride {} records {}, {format:?}, {:?}, index {:?}, offset {} \
             + {}, reach for vertices 0 to 3: {:?}",
            load.address(),
            load.stride(),
            load.records(),
            load.shape,
            load.index,
            load.offset,
            load.scalar_offset,
            load.reach(&(0..=3), &(0..=0)),
        );
    }
    binary.registers.buffer_shapes = loads.iter().map(|load| load.shape).collect();
    let program = compile(binary).expect("the program for these shapes");
    println!(
        "{} words, {} loads",
        program.resources.words.len(),
        program.resources.fetched.len()
    );
}
