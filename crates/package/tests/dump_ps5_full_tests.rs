//! The full-coverage opt-in hash run (docs/06 §2): every inner file of the owner's GTA VI
//! package, decoded in chunks and compared byte-hash against the owner's extracted folder
//! oracle — including the 62 large archives the KRAKEN wave left unverified. The run records a
//! per-file checkpoint under the ignored workspace `build` area, so a rerun skips verified
//! files and resumes partial ones. Without `PSXRS_DUMP_PS5` and `PSXRS_DUMP_PS5_FOLDER` the
//! test reports and passes.

use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::time::Instant;

use package::formats::selfelf;
use package::services::{Pkg5, Pkg5Vfs};
use sha2::{Digest, Sha256};

mod pkg5_support;
use pkg5_support::checkpoint::Checkpoint;

/// Read chunks of 64 MiB keep decode memory bounded while the archives run to terabyte scale.
const CHUNK: u64 = 64 * 1024 * 1024;

fn dumps() -> Option<(String, String)> {
    let pkg = std::env::var("PSXRS_DUMP_PS5")
        .ok()
        .filter(|v| !v.is_empty());
    let folder = std::env::var("PSXRS_DUMP_PS5_FOLDER")
        .ok()
        .filter(|v| !v.is_empty());
    Some((pkg?, folder?))
}

/// The requested worker count, for bounded heavy runs on this machine's storage; absent, the
/// VFS keeps its automatic choice.
fn requested_workers() -> Option<usize> {
    std::env::var("PSXRS_DUMP_PS5_WORKERS")
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|workers| *workers > 0)
}

/// The folder oracle: `app0\<rel>` holds the raw package bytes, `source\<rel>` the SELF-unwrapped
/// ELF, `sce_sys\<name>` the CNT entries.
fn folder_map(root: &Path) -> Result<std::collections::HashMap<String, PathBuf>, String> {
    let mut map = std::collections::HashMap::new();
    for (base, prefix) in [("app0", ""), ("source", "source/"), ("sce_sys", "sce_sys/")] {
        let dir = root.join(base);
        let mut stack = vec![dir.clone()];
        while let Some(current) = stack.pop() {
            let entries =
                std::fs::read_dir(&current).map_err(|e| format!("{}: {e}", dir.display()))?;
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let relative = path
                    .strip_prefix(&dir)
                    .map_err(|_| "strip".to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                map.insert(format!("{prefix}{relative}"), path);
            }
        }
    }
    Ok(map)
}

/// The ignored `build` area at the workspace root, where checkpoint state lives.
fn build_area() -> Option<PathBuf> {
    Some(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)?
            .join("build"),
    )
}

/// Hash-compares one file's decoded bytes against its folder counterpart in chunks, recording
/// the checkpoint after every chunk. SELF counterparts unwrap whole (they are small; the raw
/// `app0` counterparts of the big archives need no unwrapping).
fn verify_file(
    vfs: &Pkg5Vfs,
    path: &str,
    size: u64,
    counterpart: &Path,
    resume: u64,
    checkpoint: &mut Checkpoint,
) -> Result<(), String> {
    if size == 0 {
        checkpoint
            .record(path, size, size)
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let from_source = counterpart
        .to_string_lossy()
        .replace('\\', "/")
        .contains("/source/");
    if from_source {
        let bytes = vfs.read_file(path).map_err(|e| e.to_string())?;
        let plain = if selfelf::is_self(&bytes) {
            selfelf::unwrap(path, &bytes).map_err(|e| e.to_string())?
        } else {
            bytes
        };
        let expected = std::fs::read(counterpart).map_err(|e| e.to_string())?;
        assert_eq!(plain.len(), expected.len(), "{path} length");
        assert_eq!(sha256_of(&plain), sha256_of(&expected), "{path} hash");
        checkpoint
            .record(path, size, size)
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let mut file = std::fs::File::open(counterpart).map_err(|e| e.to_string())?;
    if resume > 0 {
        file.seek(std::io::SeekFrom::Start(resume))
            .map_err(|e| e.to_string())?;
    }
    let mut package = Sha256::new();
    let mut oracle = Sha256::new();
    let mut expected = vec![0u8; CHUNK as usize];
    let mut offset = resume;
    while offset < size {
        let take = CHUNK.min(size - offset) as usize;
        let got = vfs
            .read_range(path, offset, take)
            .map_err(|e| e.to_string())?;
        file.read_exact(&mut expected[..take])
            .map_err(|e| e.to_string())?;
        assert_eq!(got.len(), take, "{path} chunk length");
        let (got_hash, expected_hash) = (sha256_of(&got), sha256_of(&expected[..take]));
        assert_eq!(got_hash, expected_hash, "{path} chunk at {offset}");
        package.update(&got);
        oracle.update(&expected[..take]);
        offset += take as u64;
        checkpoint
            .record(path, size, offset)
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(
        format!("{:x}", package.clone().finalize()),
        format!("{:x}", oracle.clone().finalize()),
        "{path} total hash"
    );
    Ok(())
}

fn sha256_of(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

#[test]
fn the_real_ps5_package_hash_verifies_completely() {
    let Some((pkg, folder)) = dumps() else {
        println!(
            "skipped: set PSXRS_DUMP_PS5 and PSXRS_DUMP_PS5_FOLDER to the owner's dump and folder"
        );
        return;
    };
    let package = Pkg5::open(Path::new(&pkg)).expect("the package opens");
    let vfs = match requested_workers() {
        Some(workers) => {
            Pkg5Vfs::open_with_workers(Path::new(&pkg), workers).expect("the package VFS opens")
        }
        None => Pkg5Vfs::open(Path::new(&pkg)).expect("the package VFS opens"),
    };
    let oracle = folder_map(Path::new(&folder)).expect("the folder walks");
    let game = package.game();
    assert_eq!(game.title_id, "PPSA38500");
    let pkg_len = std::fs::metadata(&pkg).expect("the package length").len();
    let key = format!("{}_{}", game.title_id, pkg_len);
    let area = build_area().expect("the workspace root is found");
    let mut checkpoint = Checkpoint::open(&area, &key).expect("the checkpoint opens");

    let started = Instant::now();
    let mut verified_files = 0usize;
    let mut verified_bytes = 0u64;
    let mut unchecked_files = 0usize;
    let mut unchecked_bytes = 0u64;
    let total_files = package.files().len();
    for file in package.files() {
        let resume = checkpoint.verified(&file.path, file.size);
        if resume == file.size {
            verified_files += 1;
            verified_bytes += file.size;
            println!("skipped via checkpoint: {}", file.path);
            continue;
        }
        let Some(counterpart) = oracle
            .get(&file.path)
            .or_else(|| oracle.get(&format!("source/{}", file.path)))
        else {
            unchecked_files += 1;
            unchecked_bytes += file.size;
            println!("no counterpart: {}", file.path);
            continue;
        };
        if resume > 0 {
            println!(
                "resuming {} at {} MiB of {} MiB",
                file.path,
                resume / (1024 * 1024),
                file.size / (1024 * 1024)
            );
        }
        let before = Instant::now();
        verify_file(
            &vfs,
            &file.path,
            file.size,
            counterpart,
            resume,
            &mut checkpoint,
        )
        .expect("the file verifies");
        verified_files += 1;
        verified_bytes += file.size;
        if file.size > CHUNK {
            println!(
                "verified {} ({} MiB) from {} in {:.1}s",
                file.path,
                file.size / (1024 * 1024),
                resume / (1024 * 1024),
                before.elapsed().as_secs_f64()
            );
        }
    }
    assert_eq!(
        unchecked_files, 0,
        "every file has a counterpart and verified"
    );
    assert_eq!(unchecked_bytes, 0, "every byte is verified");
    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    println!(
        "full verification: {verified_files}/{total_files} files, {:.2} GiB in {elapsed:.1}s; workers {}, aggregate {:.1} MiB/s; unverified {unchecked_files} files, {unchecked_bytes} bytes",
        verified_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
        vfs.worker_count(),
        verified_bytes as f64 / elapsed / (1024.0 * 1024.0),
    );
}
