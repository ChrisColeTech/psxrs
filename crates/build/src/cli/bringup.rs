//! The per-title static bring-up diff verb: census plus implemented-vs-missing import inventory.

mod unreached;

use std::collections::BTreeMap;
use std::path::Path;

use crate::constants::{out, words};

/// The registry is built only to enumerate registrations; the direct-memory size is a run-time
/// value read from a built package's process parameters, never observed by this verb, so the
/// placeholder zero changes no registered entry.
const DIFF_DIRECT_MEMORY: u64 = 0;

pub fn run(source: &str) -> i32 {
    let report = match loader::census(Path::new(source)) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("{}: {}", words::PROGRAM, error);
            return out::EXIT_FAILED;
        }
    };
    let mut registry = os::Registry::default();
    if let Err(error) = register_all(&mut registry, source) {
        eprintln!("{}: {}", words::PROGRAM, error);
        return out::EXIT_FAILED;
    }
    println!("{} {}", words::LABEL_CONSOLE, report.console);
    println!("{} {}", words::LABEL_TITLE_ID, report.title_id);
    println!("{} {}", words::LABEL_TITLE, report.title);
    println!("{} {}", words::LABEL_EXECUTABLES, report.executables.len());
    println!("{} {}", words::LABEL_MODULES, report.module_count());
    println!("{} {}", words::LABEL_IMPORTS, report.totals.imports);
    println!(
        "{} {}",
        words::LABEL_UNRESOLVED_IMPORTS,
        report.totals.unresolved_imports
    );
    println!(
        "{} {}",
        words::LABEL_UNKNOWN_LIBRARY_IDS,
        report.unknown_library_ids
    );
    let implemented = registry.implemented();
    println!("{} {}", words::LABEL_IMPLEMENTED, implemented.len());
    println!("{} {}", words::LABEL_HOST_DATA, os::SYMBOLS.len());
    let mut unresolved: Vec<&loader::model::MissingImport> = report.missing.iter().collect();
    unresolved.sort_by(|left, right| {
        (left.library.as_str(), left.nid.as_str())
            .cmp(&(right.library.as_str(), right.nid.as_str()))
    });
    unresolved.dedup_by(|left, right| left.library == right.library && left.nid == right.nid);
    let missing: Vec<&loader::model::MissingImport> = unresolved
        .iter()
        .copied()
        .filter(|import| !registry.contains(&import.library, &import.nid))
        .filter(|import| os::host_data_symbol(&import.library, &import.nid).is_none())
        .collect();
    println!("{} {}", words::LABEL_UNIQUE_IMPORTS, unresolved.len());
    println!(
        "{} {}",
        words::LABEL_COVERED_IMPORTS,
        unresolved.len() - missing.len()
    );
    println!("{} {}", words::LABEL_MISSING_IMPORTS, missing.len());
    let mut per_library = BTreeMap::<&str, usize>::new();
    for import in &missing {
        *per_library.entry(import.library.as_str()).or_default() += 1;
    }
    for (library, count) in per_library {
        let registered = implemented
            .iter()
            .filter(|(module, _, _)| *module == library)
            .count();
        println!(
            "{} {} {} {}",
            words::LABEL_DIFF_LIBRARY,
            library,
            count,
            registered
        );
    }
    for import in &missing {
        let name = os::nid_name(&import.library, &import.nid).unwrap_or("-");
        // Who asks for it: the executables that import this pair, in the census's order.
        let requesters: Vec<&str> = report
            .missing
            .iter()
            .filter(|other| other.library == import.library && other.nid == import.nid)
            .map(|other| other.requester.as_str())
            .collect();
        println!(
            "{} {} {} {} {}",
            words::LABEL_MISSING_NID,
            import.library,
            import.nid,
            name,
            requesters.join(",")
        );
    }
    out::EXIT_OK
}

/// Every family `lift-run` registers, including the ones it registers per run (flexible memory,
/// modules, process parameters, files, PlayGo). Their handlers read their run-time inputs only
/// when called, which this verb never does; the placeholders only let the names be enumerated.
fn register_all(registry: &mut os::Registry, source: &str) -> Result<(), os::RegistryError> {
    let kernel = os::register_kernel(registry, DIFF_DIRECT_MEMORY)?;
    unreached::register(registry, &kernel)?;
    os::register_flexible_memory(registry, DIFF_DIRECT_MEMORY)?;
    os::register_modules(registry, Vec::new())?;
    os::register_process_parameters(registry, None)?;
    super::lift_run::families::register(registry, Default::default())?;
    let root = Path::new(source).to_path_buf();
    let vfs = os::Vfs::new(root.clone());
    os::late_modules::register_late_modules(registry, &kernel, vfs.clone(), Vec::new())?;
    os::register_files(registry, vfs.clone())?;
    let (memory, mapper) = unreached::memory();
    os::register_ampr(registry, vfs, memory, mapper)?;
    super::lift_run::families::register_saves(registry, os::Vfs::new(root.clone()), "", None)?;
    super::lift_run::families::register_movies(registry, os::Vfs::new(root.clone()))?;
    os::register_np_trophy(registry, os::Vfs::new(root.clone()))?;
    os::register_app_parameters(registry, os::Vfs::new(root.clone()))?;
    os::register_playgo(registry, os::Vfs::new(root), os::SYSTEM_LANGUAGE)?;
    os::register_ps5(registry, Vec::new())?;
    os::register_process_arguments(registry, super::lift_run::started_with())
}
