//! **Diagnostic, opt-in** (docs/waves/D2.md). Runs one real record
//! (`PSXRS_DIAG_COMPUTE_RECORD`'s `<hash>.rec`) on one path or both, whole dispatch, a number of
//! times, and prints each run's device time, so a profiler (`xctrace`) can watch one path
//! alone; with an output folder it writes both paths' blobs that differ, for reading offline.
//!
//! `PSXRS_VULKAN=1` and `PSXRS_DIAG_D2_RECORD=<file.rec>`; `PSXRS_DIAG_D2_PATH=lane|wave|both`
//! (both when unset); `PSXRS_DIAG_D2_REPEAT=<n>` (1 when unset); `PSXRS_DIAG_D2_OUT=<folder>`
//! (both paths only).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "support/real_records.rs"]
mod real_records;
#[path = "support/record_memory.rs"]
mod record_memory;
#[path = "support/wave_memory.rs"]
mod wave_memory;

use std::time::{Duration, Instant};

use gpu::formats::compute_record::ComputeRecord;
use record_memory::RecordMemory;

fn wave_gpu() -> Duration {
    (gpu::take_batch_times().iter())
        .filter(|it| it.measured > 0)
        .map(|it| it.gpu)
        .sum()
}

/// One run of `path` on a fresh copy of the record's memory, and that memory after.
fn run(path: &str, record: &ComputeRecord, binary: &shader::ShaderBinary) -> RecordMemory {
    let memory = RecordMemory::new(record);
    let started = Instant::now();
    gpu::take_batch_times();
    let gpu_time = match path {
        "lane" => {
            let bound = gpu::execute_lane(binary, record.groups, &memory).expect("lane");
            format!("{:?} (bound {bound:?})", bound.gpu)
        }
        _ => {
            gpu::execute_wave(binary, record.resources, record.groups, &memory).expect("wave");
            format!("{:?}", wave_gpu())
        }
    };
    let host = started.elapsed();
    println!("d2 {path} gpu {gpu_time} host {host:?}");
    // The whole memory after the run, as one digest: two builds or settings that leave the same
    // digest wrote the same bytes (D3: rounding with and without `NoContraction`).
    if std::env::var_os("PSXRS_DIAG_D2_DIGEST").is_some() {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for (address, bytes) in memory.blobs() {
            std::hash::Hash::hash(&address, &mut hasher);
            std::hash::Hash::hash(&bytes, &mut hasher);
        }
        println!(
            "d2 {path} digest {:016x}",
            std::hash::Hasher::finish(&hasher)
        );
    }
    // Every blob after the run, to compare two builds or settings byte for byte (F1).
    if let Ok(out) = std::env::var("PSXRS_DIAG_D2_DUMP") {
        std::fs::create_dir_all(&out).expect("dump folder");
        for (address, bytes) in memory.blobs() {
            std::fs::write(format!("{out}/{path}-{address:x}.bin"), bytes).expect("write");
        }
    }
    memory
}

/// `PSXRS_DIAG_D2_COUNT=<dump folder>`: each `<hash>.bin` (`PSXRS_DIAG_COMPUTE_DUMP`) with its
/// instruction count, for the per-program cost table (no device).
#[test]
fn diag_hot_pair_counts_each_programs_instructions() {
    let Ok(folder) = std::env::var("PSXRS_DIAG_D2_COUNT") else {
        println!("skipped: set PSXRS_DIAG_D2_COUNT=<dump folder>");
        return;
    };
    let mut paths: Vec<_> = std::fs::read_dir(&folder)
        .expect("folder")
        .filter_map(|it| it.ok().map(|it| it.path()))
        .filter(|it| it.extension().is_some_and(|it| it == "bin"))
        .collect();
    paths.sort();
    for path in paths {
        let code = std::fs::read(&path).expect("code");
        let count = shader::disassemble(shader::Generation::Gfx7, &code).map(|it| it.len());
        println!("d2 count {} {count:?}", path.display());
    }
}

#[test]
fn diag_hot_pair_runs_one_record_on_one_path() {
    let Ok(file) = std::env::var("PSXRS_DIAG_D2_RECORD") else {
        println!("skipped: set PSXRS_DIAG_D2_RECORD=<file.rec>");
        return;
    };
    if !wave_memory::enabled() {
        return;
    }
    let bytes = std::fs::read(&file).expect("record");
    let record = ComputeRecord::from_bytes(&bytes).expect("a record");
    let binary = real_records::binary(&record);
    let path = std::env::var("PSXRS_DIAG_D2_PATH").unwrap_or_else(|_| "both".into());
    let repeat: u32 = std::env::var("PSXRS_DIAG_D2_REPEAT")
        .ok()
        .and_then(|it| it.parse().ok())
        .unwrap_or(1);
    println!(
        "d2 record {file} dispatch #{} groups {:?}",
        record.dispatch, record.groups
    );
    let paths: Vec<&str> = match path.as_str() {
        "both" => vec!["lane", "wave"],
        one => vec![one],
    };
    let mut last = Vec::new();
    for _ in 0..repeat {
        last = paths.iter().map(|it| run(it, &record, &binary)).collect();
    }
    let Ok(out) = std::env::var("PSXRS_DIAG_D2_OUT") else {
        return;
    };
    let [lanes, waves] = &last[..] else {
        return;
    };
    std::fs::create_dir_all(&out).expect("output folder");
    for ((at, a), (_, b)) in lanes.blobs().iter().zip(waves.blobs()) {
        if a != &b {
            std::fs::write(format!("{out}/lane-{at:x}.bin"), a).expect("write");
            std::fs::write(format!("{out}/wave-{at:x}.bin"), &b).expect("write");
            println!("d2 blob {at:#x} differs, written");
        }
    }
}
