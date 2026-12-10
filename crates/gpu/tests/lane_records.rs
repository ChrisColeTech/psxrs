//! The lane path against the wave model on dumped dispatches (docs/waves/W1c.md §2, §4): each
//! program `PSXRS_DIAG_COMPUTE_DUMP` wrote, with its dumped group and user data, runs one group
//! both ways over the same synthetic guest memory (`support/synthetic_record.rs`), and every
//! word they leave must match, bit for bit. A program whose difference has a settled cause
//! not fixed in this wave (`SETTLED`, each proven in W1c.md §4) is reported, not failed. A
//! difference that is only the same words in other places is named as such.
//!
//! Opt-in: `PSXRS_VULKAN=1` and `PSXRS_LANE_RECORDS=<dump folder>`; one program with
//! `PSXRS_LANE_RECORD=<hash>` (run each in its own process with a timeout). Bisect a difference
//! with `support/record_probe.rs`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/compute_dumps.rs"]
mod compute_dumps;
#[path = "../../shader/tests/support/wave_images.rs"]
mod wave_images;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/record_probe.rs"]
mod record_probe;
#[path = "support/synthetic_record.rs"]
mod synthetic_record;
#[path = "support/wave_memory.rs"]
mod wave_memory;

use synthetic_record::{WORDS, record};
use wave_memory::{GUEST, enabled};

/// Programs whose lane and wave results differ for a cause settled in W1c.md §4, and which.
const SETTLED: [(&str, &str); 1] = [(
    "be8d8f81",
    "L-1: same-address stores in device order, not D2's last lane (W2c)",
)];

#[test]
fn the_lane_path_leaves_what_the_wave_model_leaves_on_dumped_dispatches() {
    let Ok(folder) = std::env::var("PSXRS_LANE_RECORDS") else {
        println!("skipped: set PSXRS_LANE_RECORDS=<dump folder>");
        return;
    };
    if !enabled() {
        return;
    }
    let only = std::env::var("PSXRS_LANE_RECORD").ok();
    let mut failed = Vec::new();
    for dumped in compute_dumps::all(std::path::Path::new(&folder)) {
        let other = only
            .as_ref()
            .is_some_and(|it| !dumped.name.contains(it.as_str()));
        if other || shader::compile_lane(&dumped.binary).is_err() {
            continue;
        }
        record_probe::show(&dumped);
        let mut record = match record(&dumped) {
            Ok(record) => record,
            Err(reason) => {
                println!("{} | no record: {reason}", dumped.name);
                continue;
            }
        };
        let mut binary = dumped.binary.clone();
        binary.registers.user_sgprs = record.user.clone();
        record_probe::cut(&mut binary.code, &mut record);
        let (lanes, waves) = (record.memory(), record.memory());
        let lane = gpu::execute_lane(&binary, [1, 1, 1], &lanes);
        let wave = gpu::execute_wave(&binary, dumped.resources, [1, 1, 1], &waves);
        let lane = match (lane, wave) {
            (Ok(lane), Ok(())) => lane,
            (lane, wave) => {
                println!("{} | not run: lane {lane:?}, wave {wave:?}", dumped.name);
                failed.push(dumped.name.clone());
                continue;
            }
        };
        let (a, b) = (lanes.read(WORDS), waves.read(WORDS));
        let at = |i: usize| GUEST + 4 * i as u64;
        let differ: Vec<usize> = (0..WORDS).filter(|i| a[*i] != b[*i]).collect();
        let written = (0..WORDS)
            .filter(|i| a[*i] != record.before(at(*i)))
            .count();
        let (name, count) = (&dumped.name, differ.len());
        println!("{name} | {lane:?} | {written} words written | {count} differ");
        let sorted = |words: &[u32]| {
            let mut found: Vec<u32> = differ.iter().map(|i| words[*i]).collect();
            found.sort_unstable();
            found
        };
        if count > 0 && sorted(&a) == sorted(&b) {
            println!("    the same words in other places");
        }
        for i in differ.iter().take(8) {
            println!(
                "    {:#x}: lane {:#010x}, wave {:#010x}",
                at(*i),
                a[*i],
                b[*i]
            );
        }
        match SETTLED.iter().find(|it| name.ends_with(it.0)) {
            Some((_, why)) if count > 0 => println!("    settled: {why}"),
            _ if count > 0 => failed.push(name.clone()),
            _ => {}
        }
    }
    assert!(failed.is_empty(), "lane and wave differ: {failed:?}");
}
