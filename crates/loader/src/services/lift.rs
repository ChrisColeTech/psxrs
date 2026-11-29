//! Production assembly of census roots and reachable instruction extents.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::analysis::{cfg, exceptions, roots};
use crate::formats::{address, parse};
use crate::model::{Error, LiftFunction, LiftInstruction, LiftModule, LiftProgram};

pub fn load_lift_program(path: &Path) -> Result<LiftProgram, Error> {
    let report = crate::census(path)?;
    let source = package::open_executables(path)?;
    let mut modules = Vec::with_capacity(source.files.len());
    for file in source.files {
        let image = parse(&file.path, &file.bytes)?;
        let seeds = roots::discover(&image, &file.bytes);
        let analysis = cfg::analyze(&image, &file.bytes, &seeds)?;
        let roots: Vec<u64> = analysis.functions.iter().copied().collect();
        let (lsda, setjmp) =
            exceptions::resumable(&image, &file.bytes, &roots, &analysis.code_extents);
        let resumable: BTreeSet<u64> = lsda.union(&setjmp).copied().collect();
        let functions = assemble(
            &image,
            &file.bytes,
            &analysis.functions,
            &analysis.code_extents,
        )?;
        let imports = image
            .dynamic
            .imports(&file.path)
            .map_err(|reason| Error::new(&file.path, 0, "imports", reason))?;
        modules.push(LiftModule {
            path: file.path,
            main: file.is_main,
            sha256: hash(&file.bytes),
            entry: image.entry,
            functions: functions
                .into_iter()
                .map(|mut function| {
                    function.resumable = resumable.contains(&function.start);
                    function
                })
                .collect(),
            imports,
        });
    }
    let function_count: u64 = modules
        .iter()
        .map(|module| module.functions.len() as u64)
        .sum();
    let instruction_count: u64 = modules
        .iter()
        .flat_map(|module| &module.functions)
        .map(|function| function.instructions.len() as u64)
        .sum();
    if function_count != report.totals.functions || instruction_count != report.totals.instructions
    {
        return Err(Error::new(
            path.display().to_string(),
            0,
            "lift assembly",
            format!(
                "assembled {function_count} functions/{instruction_count} instructions, expected {}/{}",
                report.totals.functions, report.totals.instructions
            ),
        ));
    }
    Ok(LiftProgram { report, modules })
}

fn assemble(
    image: &crate::model::ElfImage,
    data: &[u8],
    roots: &BTreeSet<u64>,
    decoded: &BTreeMap<u64, usize>,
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

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
