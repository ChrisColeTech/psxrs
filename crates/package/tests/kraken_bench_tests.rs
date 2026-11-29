//! Opt-in apples-to-apples package benchmark. It alternates sequential and explicit parallel
//! reads over the PKG5 baseline set: every inner file at most 16 MiB plus `eboot.bin`.

use std::path::Path;
use std::time::{Duration, Instant};

use psxrs_package::Error;
use psxrs_package::constants::kraken;
use psxrs_package::model::VfsReadProfile;
use psxrs_package::services::{Pkg5, Pkg5Vfs};
use sha2::{Digest, Sha256};

const BASELINE_LIMIT: u64 = 16 * 1024 * 1024;
const TRIALS: usize = 4;

#[derive(Clone, Debug)]
struct ResultRow {
    trial: usize,
    order: usize,
    workers: usize,
    bytes: u64,
    wall: Duration,
    stages: VfsReadProfile,
    digest: [u8; 32],
}

#[test]
fn benchmark_same_files_with_one_and_many_workers() {
    let Ok(pkg) = std::env::var("PSXRS_DUMP_PS5") else {
        println!("skipped benchmark: set PSXRS_DUMP_PS5 to the owner's package");
        return;
    };
    if pkg.is_empty() {
        println!("skipped benchmark: PSXRS_DUMP_PS5 is empty");
        return;
    }
    let package = Pkg5::open(Path::new(&pkg)).expect("package opens for benchmark");
    let files: Vec<(String, u64)> = package
        .files()
        .iter()
        .filter(|file| file.size <= BASELINE_LIMIT || file.path == "eboot.bin")
        .map(|file| (file.path.clone(), file.size))
        .collect();
    let bytes: u64 = files.iter().map(|file| file.1).sum();
    println!(
        "benchmark set: {} files, {bytes} logical bytes",
        files.len()
    );
    for (path, size) in &files {
        println!("  {size}\t{path}");
    }

    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let many = available.min(kraken::MAX_WORKERS);
    assert!(many > 1, "benchmark needs a parallel worker count");
    let sequential = Pkg5Vfs::open_with_workers(Path::new(&pkg), 1).expect("sequential VFS");
    let parallel = Pkg5Vfs::open_with_workers(Path::new(&pkg), many).expect("parallel VFS");
    let mut rows = Vec::with_capacity(TRIALS * 2);
    let mut expected = None;
    for trial in 0..TRIALS {
        let order = if trial % 2 == 0 { [1, many] } else { [many, 1] };
        for (position, workers) in order.into_iter().enumerate() {
            let vfs = if workers == 1 { &sequential } else { &parallel };
            let row = run_trial(trial + 1, position + 1, workers, bytes, &files, vfs)
                .expect("benchmark trial reads");
            if let Some(digest) = expected {
                assert_eq!(row.digest, digest, "worker modes return identical bytes");
            } else {
                expected = Some(row.digest);
            }
            print_row(&row);
            rows.push(row);
        }
    }
    print_median(&rows, 1, bytes);
    print_median(&rows, many, bytes);
}

fn run_trial(
    trial: usize,
    order: usize,
    workers: usize,
    bytes: u64,
    files: &[(String, u64)],
    vfs: &Pkg5Vfs,
) -> Result<ResultRow, Error> {
    let mut wall = Duration::ZERO;
    let mut stages = VfsReadProfile::default();
    let mut hash = Sha256::new();
    for (path, _) in files {
        let started = Instant::now();
        let (data, profile) = vfs.read_file_profiled(path)?;
        wall += started.elapsed();
        stages.add(profile);
        hash.update(path.as_bytes());
        hash.update(&data);
    }
    Ok(ResultRow {
        trial,
        order,
        workers,
        bytes,
        wall,
        stages,
        digest: hash.finalize().into(),
    })
}

fn print_row(row: &ResultRow) {
    let mib = row.bytes as f64 / (1024.0 * 1024.0);
    println!(
        "trial {} order {} workers {}: {:.3}s, {:.1} MiB/s; physical {} bytes/{} reads, read {:.3}s, decode {:.3}s, assembly {:.3}s",
        row.trial,
        row.order,
        row.workers,
        row.wall.as_secs_f64(),
        mib / row.wall.as_secs_f64(),
        row.stages.physical_bytes,
        row.stages.physical_reads,
        row.stages.physical_read.as_secs_f64(),
        row.stages.decode.as_secs_f64(),
        row.stages.assembly.as_secs_f64(),
    );
}

fn print_median(rows: &[ResultRow], workers: usize, bytes: u64) {
    let mut times: Vec<f64> = rows
        .iter()
        .filter(|row| row.workers == workers)
        .map(|row| row.wall.as_secs_f64())
        .collect();
    times.sort_by(f64::total_cmp);
    let median = (times[1] + times[2]) / 2.0;
    let mib = bytes as f64 / (1024.0 * 1024.0);
    println!(
        "median workers {workers}: {median:.3}s, {:.1} MiB/s",
        mib / median
    );
}
