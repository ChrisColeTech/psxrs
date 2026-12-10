//! The lane path against the wave model on real records (docs/waves/W2c.md §3): each dispatch
//! `PSXRS_DIAG_COMPUTE_RECORD` kept runs both ways over its own guest memory (every blob a
//! section at its address, `support/record_memory.rs`), and every byte of every blob must match
//! after, bit for bit. A program whose difference is settled is listed in `SETTLED` with its
//! W2c.md entry; any other difference, or a program the lane path refuses, fails.
//!
//! Opt-in: `PSXRS_VULKAN=1` and `PSXRS_LANE_REAL_RECORDS=<record folder>`; one program with
//! `PSXRS_LANE_RECORD=<hash>`; `PSXRS_LANE_GROUPS=all` runs the recorded group count, else one
//! group (W1c's comparison).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "support/real_records.rs"]
mod real_records;
#[path = "support/record_memory.rs"]
mod record_memory;
#[path = "support/record_sets.rs"]
mod record_sets;
#[path = "support/wave_memory.rs"]
mod wave_memory;

use record_memory::RecordMemory;
use wave_memory::enabled;

/// Programs whose lane and wave results differ only in the order between waves (D3,
/// docs/waves/S1.md §3): each blob that differs must hold the same records, of one of the
/// strides given (its V#s'), in any order. Since L1-GFX7 R3 (docs/waves/L1-GFX7.md §5) a
/// wave's appends take each lane's own slot, as shadPS4's do, so an appended list's records
/// come in another order than the wave model's block per wave.
const SETTLED: [(&str, &[usize], &str); 4] = [
    ("9c61aa85", &[256], "L1-GFX7 R3, appends per lane"),
    ("df95c20b", &[256], "L1-GFX7 R3, appends per lane"),
    ("58652d72", &[256], "L1-GFX7 R3, appends per lane"),
    ("aa2fefea", &[256], "L1-GFX7 R3, appends per lane"),
];

/// Whether every blob that differs holds the same records at one of `strides`; with
/// `PSXRS_LANE_SETS` set, each such blob's largest stride (to 256) that makes it so.
fn as_sets(lanes: &RecordMemory, waves: &RecordMemory, strides: &[usize]) -> bool {
    let (a, b) = (lanes.blobs(), waves.blobs());
    if std::env::var("PSXRS_LANE_SETS").is_ok() {
        for (at, _) in record_sets::blobs_as_sets(&a, &b, 4) {
            let found = (1..=64).rev().map(|it| it * 4).find(|stride| {
                let one = record_sets::blobs_as_sets(&a, &b, *stride);
                one.iter().any(|(it, same)| *it == at && *same)
            });
            println!("    blob {at:#x}: the same records at stride {found:?}");
        }
    }
    let each = |stride: &usize| record_sets::blobs_as_sets(&a, &b, *stride);
    let found: Vec<_> = strides.iter().map(each).collect();
    let blobs = found.first().map_or(0, Vec::len);
    (0..blobs).all(|blob| found.iter().any(|it| it[blob].1))
}

/// The words that differ between two runs' blobs, as (address, lane, wave).
fn differences(lanes: &RecordMemory, waves: &RecordMemory) -> Vec<(u64, u32, u32)> {
    let mut found = Vec::new();
    for ((at, a), (_, b)) in lanes.blobs().iter().zip(waves.blobs()) {
        let pairs = a.chunks(4).zip(b.chunks(4)).enumerate();
        for (i, (x, y)) in pairs.filter(|(_, (x, y))| x != y) {
            let word = |it: &[u8]| u32::from_le_bytes(it.try_into().unwrap_or([0; 4]));
            found.push((at + 4 * i as u64, word(x), word(y)));
        }
    }
    found
}

#[test]
fn the_lane_path_leaves_what_the_wave_model_leaves_on_real_records() {
    let Ok(folder) = std::env::var("PSXRS_LANE_REAL_RECORDS") else {
        println!("skipped: set PSXRS_LANE_REAL_RECORDS=<record folder>");
        return;
    };
    if !enabled() {
        return;
    }
    let only = std::env::var("PSXRS_LANE_RECORD").ok();
    let whole = std::env::var("PSXRS_LANE_GROUPS").as_deref() == Ok("all");
    let (mut failed, mut exact, mut benign) = (Vec::new(), 0, 0);
    for recorded in real_records::all(std::path::Path::new(&folder), only.as_deref()) {
        let (name, record, binary) = (&recorded.name, &recorded.record, &recorded.binary);
        let groups = if whole { record.groups } else { [1, 1, 1] };
        let bytes: usize = record.blobs.iter().map(|it| it.1.len()).sum();
        let (lanes, waves) = (RecordMemory::new(record), RecordMemory::new(record));
        let lane = gpu::execute_lane(binary, groups, &lanes);
        gpu::take_batch_times();
        let wave = gpu::execute_wave(binary, record.resources, groups, &waves);
        let wave_gpu: std::time::Duration = (gpu::take_batch_times().iter())
            .filter(|it| it.measured > 0)
            .map(|it| it.gpu)
            .sum();
        let lane = match (lane, wave) {
            (Ok(lane), Ok(())) => lane,
            (lane, wave) => {
                println!("{name} | not run: lane {lane:?}, wave {wave:?}");
                failed.push(name.clone());
                continue;
            }
        };
        let differ = differences(&lanes, &waves);
        let count = differ.len();
        println!(
            "{name} | #{} {groups:?} of {:?} | {bytes} bytes | {lane:?} | wave gpu {wave_gpu:?} \
             | {count} words differ",
            record.dispatch, record.groups
        );
        // `PSXRS_LANE_DIFFS=<n>` lists n of them (8 when unset).
        let listed = std::env::var("PSXRS_LANE_DIFFS")
            .ok()
            .and_then(|it| it.parse().ok());
        for (at, a, b) in differ.iter().take(listed.unwrap_or(8)) {
            println!("    {at:#x}: lane {a:#010x}, wave {b:#010x}");
        }
        let settled = SETTLED.iter().find(|it| name.ends_with(it.0));
        let sets = count > 0 && as_sets(&lanes, &waves, settled.map_or(&[], |it| it.1));
        match settled {
            Some((_, _, why)) if sets => {
                println!("    settled, the same records in another order: {why}");
                benign += 1;
            }
            _ if count > 0 => failed.push(name.clone()),
            _ => exact += 1,
        }
    }
    println!("bit-exact: {exact}; benign order: {benign}; failed: {failed:?}");
    assert!(failed.is_empty(), "lane and wave differ: {failed:?}");
}
