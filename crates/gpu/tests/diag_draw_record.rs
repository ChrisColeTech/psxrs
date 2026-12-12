//! **Diagnostic, opt-in** (docs/waves/DEV5-FL.md). Runs one real draw record
//! (`PSXRS_DIAG_DRAW_RECORD`'s `<hash>-<n>.drec`) through the renderer's draw path a number of
//! times, each run alone in its batch, and prints each run's times and a digest of what the
//! draw left in each target it draws into, so a profiler (`xctrace`) can time the draw's
//! render pass and two modules (`PSXRS_DIAG_MODULE_SWAP`) can be compared by time and output.
//!
//! `PSXRS_VULKAN=1` and `PSXRS_DIAG_DRAW_REPLAY=<file.drec>`; `PSXRS_DIAG_DRAW_REPEAT=<n>`
//! (1 when unset); `PSXRS_DIAG_DRAW_BURST=<n>` draws it n times a run, back to back, so the
//! device is busy as a title's is (time a burst's later passes); `PSXRS_DIAG_DRAW_OUT=<folder>` writes each drawn target's texels there as
//! `<address>.bin`, to compare two runs byte for byte.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "support/record_memory.rs"]
mod record_memory;
#[path = "support/wave_memory.rs"]
mod wave_memory;

use std::hash::{Hash, Hasher};

use gpu::formats::draw_record::DrawRecord;
use record_memory::RecordMemory;

fn digest(bytes: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn diag_draw_record_runs_one_record() {
    let Ok(file) = std::env::var("PSXRS_DIAG_DRAW_REPLAY") else {
        println!("skipped: set PSXRS_DIAG_DRAW_REPLAY=<file.drec>");
        return;
    };
    if !wave_memory::enabled() {
        return;
    }
    let bytes = std::fs::read(&file).expect("record");
    let record = DrawRecord::from_bytes(&bytes).expect("a draw record");
    let repeat: u32 = std::env::var("PSXRS_DIAG_DRAW_REPEAT")
        .ok()
        .and_then(|it| it.parse().ok())
        .unwrap_or(1);
    println!(
        "draw replay {file}: pixel {:016x} draw #{} {:?}, {} targets, {} blobs",
        record.pixel,
        record.number,
        record.draw,
        record.targets.len(),
        record.blobs.len()
    );
    let memory = RecordMemory::of(&record.blobs);
    let burst: u32 = std::env::var("PSXRS_DIAG_DRAW_BURST")
        .ok()
        .and_then(|it| it.parse().ok())
        .unwrap_or(1);
    let replay = gpu::execute_draw_record(&record, &memory, (repeat, burst)).expect("replayed");
    assert_eq!(replay.runs.len(), repeat as usize);
    for (run, times) in replay.runs.iter().enumerate() {
        println!(
            "draw replay run {run}: gpu {:?} host {:?}",
            times.gpu, times.host
        );
    }
    let out = std::env::var("PSXRS_DIAG_DRAW_OUT").ok();
    if let Some(out) = &out {
        std::fs::create_dir_all(out).expect("output folder");
    }
    for (address, texels) in &replay.drawn {
        let nonzero = texels.iter().filter(|it| **it != 0).count();
        println!(
            "draw replay target {address:#x}: {} bytes, {nonzero} nonzero, digest {:016x}",
            texels.len(),
            digest(texels)
        );
        if let Some(out) = &out {
            std::fs::write(format!("{out}/{address:x}.bin"), texels).expect("write");
        }
    }
}
