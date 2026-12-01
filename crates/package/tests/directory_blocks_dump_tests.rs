//! The opt-in check of any PS4 fake package (docs/00 section 5): with `PSXRS_DUMP_PS4` set to a
//! package, every listed file has its own path, inode and valid blocks; the executables unwrap;
//! and the first and last bytes of files from the whole list, and of the largest one, decode.
#![allow(clippy::expect_used)]

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use package::formats::selfelf;
use package::model::pfs::PfsFile;
use package::services::{Pkg4, Pkg4Reader};

/// How many files of the list are sampled, spread evenly from its first to its last.
const SAMPLES: usize = 64;
/// The bytes read at each end of a sampled file.
const ENDS: u64 = 0x1000;

#[test]
fn a_real_package_lists_and_reads_files_from_the_whole_tree() {
    let Some(path) = std::env::var_os("PSXRS_DUMP_PS4").filter(|path| !path.is_empty()) else {
        println!("skipped: set PSXRS_DUMP_PS4 to a PS4 fake package to run this");
        return;
    };
    let package = Arc::new(Pkg4::open(Path::new(&path)).expect("the package opens"));
    let files = package.files();
    let paths: HashSet<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let inodes: HashSet<u32> = files.iter().map(|file| file.inode).collect();
    assert_eq!(paths.len(), files.len(), "every path is listed once");
    assert_eq!(inodes.len(), files.len(), "every file has its own inode");

    let mut total = 0;
    let mut empty = 0;
    for file in files {
        if file.size == 0 {
            empty += 1;
            assert!(package.read(&file.path).expect("reads").is_empty());
        }
        let reader = Pkg4Reader::open(&package, &file.path).expect("its blocks are valid");
        assert_eq!(reader.expect("it is listed").size(), file.size as u64);
        total += file.size;
    }
    println!("{} files ({empty} empty), {total} bytes", files.len());

    let last = files.len() - 1;
    let samples = SAMPLES.min(files.len());
    for number in 0..samples {
        read_ends(
            &package,
            &files[number * last / samples.max(2).saturating_sub(1)],
        );
    }
    let largest = files.iter().max_by_key(|file| file.size).expect("a file");
    read_ends(&package, largest);
    println!(
        "{samples} samples and the largest ({} bytes) decode",
        largest.size
    );

    let mut executables = 0;
    for file in files {
        if file.path == "eboot.bin" || file.path.ends_with(".prx") {
            let bytes = package.read(&file.path).expect("reads");
            assert_eq!(bytes.len() as i64, file.size);
            let plain = selfelf::unwrap(&file.path, &bytes).expect("unwraps");
            assert!(selfelf::is_elf(&plain), "an executable is a plain ELF");
            executables += 1;
        }
    }
    println!("{executables} executables unwrap");
}

fn read_ends(package: &Arc<Pkg4>, file: &PfsFile) {
    if file.size == 0 {
        return;
    }
    let mut reader = Pkg4Reader::open(package, &file.path)
        .expect("its blocks are valid")
        .expect("it is listed");
    let size = reader.size();
    let count = ENDS.min(size);
    let mut bytes = vec![0u8; count as usize];
    for offset in [0, size - count] {
        let read = reader.read_at(offset, &mut bytes).expect("decodes");
        assert_eq!(read as u64, count);
    }
}
