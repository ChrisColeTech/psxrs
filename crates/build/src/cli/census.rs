//! The offline executable and patch census developer verb.

use std::path::Path;

use crate::constants::{out, words};

pub fn run(source: &str) -> i32 {
    let report = match loader::census(Path::new(source)) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("{}: {}", words::PROGRAM, error);
            return out::EXIT_FAILED;
        }
    };
    println!("{} {}", words::LABEL_CONSOLE, report.console);
    println!("{} {}", words::LABEL_TITLE_ID, report.title_id);
    println!("{} {}", words::LABEL_TITLE, report.title);
    println!("{} {}", words::LABEL_EXECUTABLES, report.executables.len());
    println!("{} {}", words::LABEL_MODULES, report.module_count());
    for file in &report.executables {
        println!("{} {} {}", words::LABEL_FILE, file.path, file.sha256);
    }
    let counts = &report.totals;
    println!("{} {}", words::LABEL_IMPORTS, counts.imports);
    println!("{} {}", words::LABEL_EXPORTS, counts.exports);
    println!(
        "{} {}",
        words::LABEL_UNRESOLVED_IMPORTS,
        counts.unresolved_imports
    );
    for unresolved in &report.unresolved {
        println!(
            "{} {} {} {}",
            words::LABEL_UNRESOLVED_LIBRARY,
            unresolved.requester,
            unresolved.library,
            unresolved.count
        );
    }
    println!(
        "{} {}",
        words::LABEL_UNKNOWN_LIBRARY_IDS,
        report.unknown_library_ids
    );
    println!("{} {}", words::LABEL_FUNCTIONS, counts.functions);
    println!("{} {}", words::LABEL_INSTRUCTIONS, counts.instructions);
    println!("{} {}", words::LABEL_BYTES, counts.decoded_bytes);
    println!(
        "{} {}",
        words::LABEL_UNKNOWN_BYTES,
        counts.unknown_executable_bytes
    );
    println!("{} {}", words::LABEL_INDIRECT_CALLS, counts.indirect_calls);
    println!("{} {}", words::LABEL_INDIRECT_JUMPS, counts.indirect_jumps);
    println!(
        "{} {}",
        words::LABEL_JUMP_TABLES,
        counts.jump_table_candidates
    );
    let patches = &report.patches;
    println!("{} {}", words::LABEL_FS, patches.fs_memory);
    println!("{} {}", words::LABEL_SSE4A, patches.sse4a);
    println!("{} {}", words::LABEL_SYSTEM, patches.raw_system);
    println!("{} {}", words::LABEL_CACHE, patches.cache_flush);
    println!("{} {}", words::LABEL_AMD, patches.amd_only);
    println!("{} {}", words::LABEL_SHORT, patches.short_sites);
    println!("{} {}", words::LABEL_RED_ZONE, patches.red_zone_leaves);
    println!("{} {}", words::LABEL_SSE, patches.scalar_sse);
    println!("{} {}", words::LABEL_AVX, patches.avx);
    println!("{} {}", words::LABEL_AVX512, patches.avx512);
    println!("{} {}", words::LABEL_X87, patches.x87_mmx);
    out::EXIT_OK
}
