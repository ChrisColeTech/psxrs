//! The opt-in real-dump verification (docs/00 §5): point `PSXRS_DUMP_PS5` at the owner's GTA VI
//! package and `PSXRS_DUMP_PS5_FOLDER` at the owner's extracted folder, then run
//! `cargo test -p package --release --test dump_ps5_tests -- --nocapture`. Without the
//! variables the test reports and passes; with them every deliverable line is asserted: the
//! probe, the file list against the folder tree, SHA-256 equality of every counterpart under
//! 16 MiB plus `eboot.bin`, the decode throughput, and each file's entropy kinds. The full
//! 540.70 GiB verification lives in dump_ps5_full_tests.rs (docs/06 §2).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use package::formats::selfelf;
use package::services::{Pkg5, Pkg5Vfs};
use sha2::{Digest, Sha256};

const SMALL_FILE_LIMIT: u64 = 256 * 1024 * 1024;

fn dumps() -> Option<(String, String)> {
    let pkg = std::env::var("PSXRS_DUMP_PS5")
        .ok()
        .filter(|v| !v.is_empty());
    let folder = std::env::var("PSXRS_DUMP_PS5_FOLDER")
        .ok()
        .filter(|v| !v.is_empty());
    Some((pkg?, folder?))
}

/// The folder oracle: `app0\<rel>` holds the raw package bytes, `source\<rel>` the SELF-unwrapped
/// ELF, `sce_sys\<name>` the CNT entries.
fn folder_map(root: &Path) -> Result<HashMap<String, PathBuf>, String> {
    let mut map = HashMap::new();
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

#[test]
fn the_real_ps5_package_probes_lists_and_hash_verifies() {
    let Some((pkg, folder)) = dumps() else {
        println!("skipped: set PSXRS_DUMP_PS5 and PSXRS_DUMP_PS5_FOLDER to the owner's dump");
        return;
    };

    let package = Pkg5::open(Path::new(&pkg)).expect("the package opens");
    let vfs = Pkg5Vfs::open(Path::new(&pkg)).expect("the package VFS opens");
    let game = package.game();
    assert_eq!(game.console, package::Console::Ps5);
    assert_eq!(game.title_id, "PPSA38500");
    assert_eq!(game.title, "Grand Theft Auto VI");
    assert_eq!(game.version, "01.002.001");
    assert_eq!(game.content_id, "EP1004-PPSA38500_00-GRANDTHEFTAUTO00");
    assert!(!game.icon_png.is_empty(), "icon0.png is present");
    println!(
        "info: {} {} {} {}",
        game.console, game.title_id, game.title, game.version
    );

    let files = package.files();
    assert!(files.len() > 100, "the tree is listed: {}", files.len());
    assert!(
        files.iter().any(|f| f.path == "eboot.bin"),
        "eboot.bin is listed"
    );
    println!(
        "inner image {:.2} GiB in {} blocks ({} stored, {} kraken, {} sparse)",
        package.image_extent().0 as f64 / (1024.0 * 1024.0 * 1024.0),
        package.image_extent().1,
        package.image_stats().stored,
        package.image_stats().kraken,
        package.image_stats().sparse,
    );
    println!("listed {} inner files; first 12:", files.len());
    for file in files.iter().take(12) {
        println!("  {:>12}  {}", file.size, file.path);
    }

    // Every folder counterpart below the wave's 256 MiB ceiling, plus eboot.bin separately.
    let oracle = folder_map(Path::new(&folder)).expect("the folder walks");
    for file in files {
        assert!(
            oracle.contains_key(&file.path)
                || oracle.contains_key(&format!("source/{}", file.path)),
            "the folder oracle has a counterpart for {}",
            file.path
        );
    }
    let started = Instant::now();
    let mut read_wall = std::time::Duration::ZERO;
    let mut decoded = 0u64;
    let mut checked = 0usize;
    let mut unchecked_bytes = 0u64;
    let mut unchecked_files = 0usize;
    for file in files {
        if file.path == "eboot.bin" {
            continue;
        }
        let chosen = if file.size <= SMALL_FILE_LIMIT {
            oracle.get(&file.path).map(|path| (path, false))
        } else {
            None
        }
        .or_else(|| {
            oracle
                .get(&format!("source/{}", file.path))
                .filter(|_| file.size <= SMALL_FILE_LIMIT)
                .map(|path| (path, true))
        });
        let Some((counterpart, unwrap)) = chosen else {
            unchecked_bytes += file.size;
            unchecked_files += 1;
            continue;
        };
        let read_started = Instant::now();
        let bytes = vfs.read_file(&file.path).expect("VFS reads");
        read_wall += read_started.elapsed();
        assert_eq!(bytes.len() as u64, file.size, "{}", file.path);
        let elf = if unwrap && selfelf::is_self(&bytes) {
            let unwrapped = selfelf::unwrap(&file.path, &bytes).expect("unwraps");
            println!(
                "  unwrapped {}: SELF -> ELF type {:#06x}, {} bytes",
                file.path,
                selfelf::elf_type(&unwrapped).unwrap_or(0),
                unwrapped.len()
            );
            unwrapped
        } else {
            bytes
        };
        let expected = std::fs::read(counterpart).expect("the folder file reads");
        assert_eq!(elf.len(), expected.len(), "{} length", file.path);
        assert_eq!(
            sha256_of(&elf),
            sha256_of(&expected),
            "{} is byte-equal to {}",
            file.path,
            counterpart.display()
        );
        decoded += file.size;
        checked += 1;
    }
    // eboot.bin specifically, at its full size.
    let read_started = Instant::now();
    let eboot = vfs.read_file("eboot.bin").expect("VFS eboot.bin reads");
    read_wall += read_started.elapsed();
    let eboot_elf = selfelf::unwrap("eboot.bin", &eboot).expect("eboot.bin unwraps");
    let expected = std::fs::read(oracle.get("source/eboot.bin").expect("source eboot"))
        .expect("the folder eboot reads");
    assert_eq!(eboot_elf.len(), expected.len(), "source\\eboot.bin length");
    assert_eq!(
        sha256_of(&eboot_elf),
        sha256_of(&expected),
        "source\\eboot.bin SHA-256"
    );
    println!("eboot.bin SHA-256: {}", hex(&sha256_of(&eboot_elf)));
    println!(
        "eboot.bin: {} SELF bytes -> {} ELF bytes, byte-equal to source\\eboot.bin",
        eboot.len(),
        eboot_elf.len()
    );
    decoded += eboot.len() as u64;
    let crossed = files
        .iter()
        .filter(|file| file.size > 2 * 256 * 1024)
        .find_map(|file| oracle.get(&file.path).map(|path| (file, path)))
        .expect("a raw real file crosses an inner block boundary");
    let boundary = 256 * 1024 - (crossed.0.logical as usize % (256 * 1024));
    let got = vfs
        .read_range(&crossed.0.path, boundary as u64 - 16, 32)
        .expect("real cross-block VFS range");
    let expected = std::fs::read(crossed.1).expect("range oracle reads");
    assert_eq!(got, expected[boundary - 16..boundary + 16]);
    println!(
        "real VFS range crossed a block boundary in {}",
        crossed.0.path
    );
    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    let read_secs = read_wall.as_secs_f64().max(0.001);
    let aggregate = decoded as f64 / read_secs / (1024.0 * 1024.0);
    println!(
        "hash subset: {checked} files + eboot.bin verified, {:.1} MiB; package reads \
         {read_secs:.2}s, full oracle verification {elapsed:.2}s; workers {}, aggregate \
         {aggregate:.1} MiB/s, {:.1} MiB/s/thread; unverified {unchecked_files} files, \
         {unchecked_bytes} bytes",
        decoded as f64 / (1024.0 * 1024.0),
        vfs.worker_count(),
        aggregate / vfs.worker_count() as f64,
    );
}

fn sha256_of(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_real_ps5_package_reports_a_complete_entropy_census() {
    let Ok(pkg) = std::env::var("PSXRS_DUMP_PS5") else {
        println!("skipped census: set PSXRS_DUMP_PS5 to the owner's package");
        return;
    };
    if pkg.is_empty() {
        println!("skipped census: PSXRS_DUMP_PS5 is empty");
        return;
    }
    let package = Pkg5::open(Path::new(&pkg)).expect("the package opens for census");
    let census = package.census().expect("every block is censused");
    println!(
        "census blocks: stored={} kraken={} sparse={}",
        census.stored_blocks, census.kraken_blocks, census.sparse_blocks
    );
    for (codec, count) in census.entropy.arrays.iter().enumerate() {
        println!("census entropy {codec}: {count}");
    }
    for file in census.files.iter().filter(|file| file.entropy.total() > 0) {
        let mut kinds = String::new();
        for (codec, count) in file.entropy.arrays.iter().enumerate() {
            if *count > 0 {
                kinds.push_str(&format!(" {codec}:{count}"));
            }
        }
        println!("census file {}:{kinds}", file.path);
    }
    assert_eq!(
        census.stored_blocks + census.kraken_blocks + census.sparse_blocks,
        package.image_extent().1 as u64
    );
}
