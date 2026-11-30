//! Production assembly of census roots and reachable instruction extents.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::analysis::{bounds, cfg, cross_jumps, demand, exceptions, roots};
use crate::formats::{address, parse};
use crate::model::{
    Error, LiftFunction, LiftInstruction, LiftModule, LiftProgram, OwnershipCounts,
};

pub fn load_lift_program(path: &Path) -> Result<LiftProgram, Error> {
    let report = crate::census(path)?;
    let source = package::open_executables(path)?;
    let mut modules = Vec::with_capacity(source.files.len());
    let mut ownership = OwnershipCounts::default();
    for file in source.files {
        let image = parse(&file.path, &file.bytes)?;
        let module_hash = hash(&file.bytes);
        let seeds = roots::discover(&image, &file.bytes);
        let analysis = cfg::analyze(&image, &file.bytes, &seeds)?;
        let mut demand_seeds = demand::roots(&module_hash);
        demand_seeds.extend(roots::legacy_init_roots(&image, &file.bytes));
        demand_seeds.extend(roots::relocated_code_roots(&image));
        ownership.conservative_functions += analysis.functions.len() as u64;
        ownership.conservative_instructions += analysis.code_extents.len() as u64;
        let strong_seeds = roots::strong(&image);
        let strong = cfg::analyze_strong(&image, &file.bytes, &strong_seeds)?;
        ownership.strong_functions += strong.functions.len() as u64;
        ownership.conservative_only_functions +=
            analysis.functions.difference(&strong.functions).count() as u64;
        ownership.proven_only_functions +=
            strong.functions.difference(&analysis.functions).count() as u64;
        ownership.conservative_only_instructions += analysis
            .code_extents
            .keys()
            .filter(|address| !strong.code_extents.contains_key(address))
            .count() as u64;
        ownership.proven_jump_table_targets += strong.counts.jump_table_candidates;
        let strong_roots =
            cross_jumps::split(&image, &file.bytes, &strong.functions, &strong.code_extents)?;
        let roots: Vec<u64> = strong_roots.iter().copied().collect();
        let (lsda, setjmp) =
            exceptions::resumable(&image, &file.bytes, &roots, &strong.code_extents);
        let resumable: BTreeSet<u64> = lsda.union(&setjmp).copied().collect();
        let function_bounds = bounds::function_bounds(&image, &strong_roots);
        let functions = assemble(
            &image,
            &file.bytes,
            &strong_roots,
            &strong.code_extents,
            &function_bounds,
        )?;
        let dynamic_functions =
            super::lift_demand::discover(&image, &file.bytes, demand_seeds, &strong_roots)?;
        let accepted: BTreeSet<u64> = functions
            .iter()
            .flat_map(|function| &function.instructions)
            .map(|instruction| instruction.address)
            .collect();
        ownership.strong_instructions += accepted.len() as u64;
        ownership.proven_only_instructions += accepted
            .iter()
            .filter(|address| !analysis.code_extents.contains_key(address))
            .count() as u64;
        ownership.outside_metadata_instructions += strong
            .code_extents
            .keys()
            .filter(|address| {
                analysis.code_extents.contains_key(address) && !accepted.contains(address)
            })
            .count() as u64;
        let imports = image
            .dynamic
            .imports(&file.path)
            .map_err(|reason| Error::new(&file.path, 0, "imports", reason))?;
        let (image_base, flat) =
            crate::formats::virtual_image::virtual_image(&file.path, &image, &file.bytes)?;
        modules.push(LiftModule {
            image_base,
            image: flat.into(),
            path: file.path,
            main: file.is_main,
            sha256: module_hash,
            entry: image.entry,
            functions: functions
                .into_iter()
                .map(|mut function| {
                    function.resumable = resumable.contains(&function.start);
                    function
                })
                .collect(),
            dynamic_functions,
            imports,
        });
    }
    if ownership.conservative_functions != report.totals.functions
        || ownership.conservative_instructions != report.totals.instructions
    {
        return Err(Error::new(
            path.display().to_string(),
            0,
            "lift assembly",
            format!(
                "assembled {} functions/{} instructions, expected {}/{}",
                ownership.conservative_functions,
                ownership.conservative_instructions,
                report.totals.functions,
                report.totals.instructions
            ),
        ));
    }
    ownership.excluded_weak_functions = ownership.conservative_only_functions;
    ownership.excluded_weak_instructions =
        ownership.conservative_only_instructions + ownership.outside_metadata_instructions;
    Ok(LiftProgram {
        report,
        modules,
        ownership,
    })
}

fn assemble(
    image: &crate::model::ElfImage,
    data: &[u8],
    roots: &BTreeSet<u64>,
    decoded: &BTreeMap<u64, usize>,
    bounds: &BTreeMap<u64, u64>,
) -> Result<Vec<LiftFunction>, Error> {
    let mut owned: BTreeMap<u64, Vec<LiftInstruction>> =
        roots.iter().map(|root| (*root, Vec::new())).collect();
    for (&address, &size) in decoded {
        let segment = image.executable_segment(address).ok_or_else(|| {
            Error::new(
                &image.file,
                address,
                "function extent",
                "instruction is not executable",
            )
        })?;
        let owner = roots
            .range(segment.address..=address)
            .next_back()
            .copied()
            .ok_or_else(|| Error::new(&image.file, address, "function extent", "missing owner"))?;
        if bounds.get(&owner).is_none_or(|end| address >= *end) {
            continue;
        }
        let bytes = address::virtual_bytes(image, data, address, size as u64, "instruction")?;
        if let Some(instructions) = owned.get_mut(&owner) {
            instructions.push(LiftInstruction {
                address,
                bytes: bytes.to_vec(),
            });
        }
    }
    Ok(owned
        .into_iter()
        .map(|(start, instructions)| LiftFunction {
            start,
            end: instructions.last().map_or(start, |instruction| {
                instruction.address + instruction.bytes.len() as u64
            }),
            resumable: false,
            instructions,
        })
        .collect())
}

pub(crate) fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
