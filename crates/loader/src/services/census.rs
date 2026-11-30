//! End-to-end source loading, ELF analysis, hashing, and report assembly.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::analysis::{cfg, exceptions, roots};
use crate::constants::{ET_SCE_DYNAMIC, ET_SCE_DYNEXEC, ET_SCE_EXEC, SHN_UNDEF};
use crate::model::{
    CensusReport, Counts, Error, ExecutableReport, Generation, MissingImport, PatchCounts,
    UnresolvedImports,
};

type ImportIdentity = (String, String);

pub fn census(source: &Path) -> Result<CensusReport, Error> {
    let source = package::open_executables(source)?;
    let generation = Generation::from(source.game.console);
    let mut pending = Vec::new();
    let mut exports = BTreeSet::new();
    for file in source.files {
        let image = crate::formats::parse(&file.path, &file.bytes)?;
        validate_type(generation, file.is_main, image.elf_type, &file.path)?;
        let seeds = roots::discover(&image, &file.bytes);
        let mut analysis = cfg::analyze(&image, &file.bytes, &seeds)?;
        let exception_counts =
            exceptions::count(&image, &file.bytes, &seeds, &analysis.code_extents);
        analysis.counts.fdes = exception_counts.fdes;
        analysis.counts.lsdas = exception_counts.lsdas;
        analysis.counts.setjmp_roots = exception_counts.setjmp_roots;
        analysis.counts.resumable_functions = exception_counts.resumable_functions;
        let imports: BTreeMap<String, String> = image
            .dynamic
            .imports(&file.path)
            .map_err(|reason| Error::new(&file.path, 0, "import identity", reason))?
            .into_iter()
            .map(|import| (import.nid, import.library))
            .collect();
        let local_exports: BTreeSet<ImportIdentity> = image
            .dynamic
            .symbols
            .iter()
            .filter(|symbol| symbol.section != SHN_UNDEF && symbol.name.contains('#'))
            .map(|symbol| identity(&image.dynamic, symbol))
            .collect::<Result<_, _>>()?;
        exports.extend(local_exports.iter().map(|(nid, _)| nid.clone()));
        analysis.counts.imports = image
            .dynamic
            .symbols
            .iter()
            .filter(|symbol| symbol.section == SHN_UNDEF && !symbol.name.is_empty())
            .count() as u64;
        analysis.counts.exports = local_exports.len() as u64;
        pending.push((
            ExecutableReport {
                path: file.path,
                main: file.is_main,
                sha256: hash(&file.bytes),
                counts: analysis.counts,
                patches: analysis.patches,
            },
            imports,
        ));
    }
    let mut executables = Vec::with_capacity(pending.len());
    let mut partition = BTreeMap::<(String, String), u64>::new();
    let mut missing = Vec::new();
    let mut unknown_library_ids = 0;
    for (mut report, imports) in pending {
        let unresolved: Vec<_> = imports
            .iter()
            .filter(|(nid, _)| !exports.contains(*nid))
            .collect();
        report.counts.unresolved_imports = unresolved.len() as u64;
        for (nid, library) in unresolved {
            if library.starts_with(crate::constants::UNKNOWN_LIBRARY_ID) {
                unknown_library_ids += 1;
            }
            missing.push(MissingImport {
                requester: report.path.clone(),
                library: library.clone(),
                nid: nid.clone(),
            });
            *partition
                .entry((report.path.clone(), library.clone()))
                .or_default() += 1;
        }
        executables.push(report);
    }
    let unresolved = partition
        .into_iter()
        .map(|((requester, library), count)| UnresolvedImports {
            requester,
            library,
            count,
        })
        .collect();
    let mut totals = Counts::default();
    let mut patches = PatchCounts::default();
    for executable in &executables {
        add_counts(&mut totals, &executable.counts);
        add_patches(&mut patches, &executable.patches);
    }
    Ok(CensusReport {
        schema: 4,
        console: generation,
        title: source.game.title,
        title_id: source.game.title_id,
        executables,
        unresolved,
        missing,
        unknown_library_ids,
        totals,
        patches,
    })
}

fn validate_type(
    generation: Generation,
    main: bool,
    elf_type: u16,
    file: &str,
) -> Result<(), Error> {
    let valid = match (generation, main) {
        (Generation::Ps4, true) => matches!(elf_type, ET_SCE_EXEC | ET_SCE_DYNEXEC),
        (Generation::Ps4, false) => matches!(elf_type, ET_SCE_EXEC | ET_SCE_DYNAMIC),
        (Generation::Ps5, true) => elf_type == ET_SCE_DYNEXEC,
        (Generation::Ps5, false) => elf_type == ET_SCE_DYNAMIC,
    };
    if valid {
        Ok(())
    } else {
        Err(Error::new(
            file,
            0x10,
            "ELF type",
            format!("type {elf_type:#x} does not match {generation}"),
        ))
    }
}

fn hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn identity(
    dynamic: &crate::model::DynamicInfo,
    symbol: &crate::model::Symbol,
) -> Result<ImportIdentity, Error> {
    dynamic
        .symbol_identity(symbol)
        .map(|value| (value.nid, value.library))
        .map_err(|reason| Error::new("census", 0, "symbol identity", reason))
}

fn add_counts(total: &mut Counts, value: &Counts) {
    total.imports += value.imports;
    total.exports += value.exports;
    total.unresolved_imports += value.unresolved_imports;
    total.functions += value.functions;
    total.instructions += value.instructions;
    total.decoded_bytes += value.decoded_bytes;
    total.unknown_executable_bytes += value.unknown_executable_bytes;
    total.direct_edges += value.direct_edges;
    total.jump_table_candidates += value.jump_table_candidates;
    total.indirect_calls += value.indirect_calls;
    total.indirect_jumps += value.indirect_jumps;
    total.fdes += value.fdes;
    total.lsdas += value.lsdas;
    total.setjmp_roots += value.setjmp_roots;
    total.resumable_functions += value.resumable_functions;
}

fn add_patches(total: &mut PatchCounts, value: &PatchCounts) {
    total.fs_memory += value.fs_memory;
    total.sse4a += value.sse4a;
    total.raw_system += value.raw_system;
    total.cache_flush += value.cache_flush;
    total.amd_only += value.amd_only;
    total.short_sites += value.short_sites;
    total.red_zone_leaves += value.red_zone_leaves;
    total.scalar_sse += value.scalar_sse;
    total.avx += value.avx;
    total.avx512 += value.avx512;
    total.x87_mmx += value.x87_mmx;
}
