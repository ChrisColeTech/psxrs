//! Opt-in, read-only real-source census checks.

use std::path::Path;

fn census(variable: &str) -> Result<Option<loader::CensusReport>, loader::Error> {
    let Ok(path) = std::env::var(variable) else {
        return Ok(None);
    };
    loader::census(Path::new(&path)).map(Some)
}

#[test]
fn owned_ps4_sources_census_when_present() {
    if let Some(report) = census("PSXRS_DUMP_PS4").expect("PS4 package census") {
        assert_eq!(report.title_id, "CUSA03235");
        assert!(!report.executables.is_empty());
        assert!(report.totals.instructions > 0);
        print_exception_counts(&report);
    }
    if let Some(report) = census("PSXRS_DUMP_PS4_FOLDER").expect("PS4 folder census") {
        assert_eq!(report.title_id, "CUSA00223");
        assert!(!report.executables.is_empty());
        assert!(report.totals.instructions > 0);
        print_exception_counts(&report);
    }
}

#[test]
fn owned_ps5_package_and_folder_match_when_present() {
    let package = census("PSXRS_DUMP_PS5").expect("PS5 package census");
    let folder = census("PSXRS_DUMP_PS5_FOLDER").expect("PS5 folder census");
    let (Some(package), Some(folder)) = (package, folder) else {
        return;
    };
    assert_eq!(package.title_id, "PPSA38500");
    assert_eq!(package.totals.unresolved_imports, 736);
    assert_eq!(package.unknown_library_ids, 0);
    assert_eq!(
        package
            .unresolved
            .iter()
            .map(|group| group.count)
            .sum::<u64>(),
        736
    );
    assert_eq!(package.executables, folder.executables);
    assert_eq!(package.totals, folder.totals);
    assert_eq!(package.patches, folder.patches);
    print_exception_counts(&package);
}

fn print_exception_counts(report: &loader::CensusReport) {
    println!(
        "{}: resumable={} fde={} lsda={} setjmp_roots={}",
        report.title_id,
        report.totals.resumable_functions,
        report.totals.fdes,
        report.totals.lsdas,
        report.totals.setjmp_roots
    );
}
