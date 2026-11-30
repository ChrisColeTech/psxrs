use std::collections::{BTreeMap, BTreeSet};

use loader::LiftProgram;
use translator::{DecodedFunction, InstructionSupport};

use super::model::{LiftError, Unsupported};

pub struct Translation {
    pub functions: Vec<DecodedFunction>,
    pub resumable: BTreeSet<u64>,
    pub entry: u64,
    pub unsupported: Vec<Unsupported>,
}

pub fn translate(
    program: &LiftProgram,
    modules: &[relinker::ModuleManifest],
) -> Result<Translation, LiftError> {
    let mut functions = Vec::new();
    let mut resumable = BTreeSet::new();
    let mut failures = BTreeMap::<(String, String), (u64, u64)>::new();
    let mut entry = None;
    for module in &program.modules {
        let runtime = modules
            .iter()
            .find(|runtime| runtime.path == module.path)
            .ok_or_else(|| LiftError(format!("{}: runtime module is missing", module.path)))?;
        let bias = runtime
            .selected_base
            .checked_sub(runtime.original_base)
            .ok_or_else(|| LiftError(format!("{}: negative runtime load bias", module.path)))?;
        if module.main {
            entry = module.entry.checked_add(bias);
        }
        for function in &module.functions {
            let extents: Vec<(u64, Vec<u8>)> = function
                .instructions
                .iter()
                .map(|instruction| (instruction.address, instruction.bytes.clone()))
                .collect();
            let decoded = translator::decode_instruction_extents(
                format!("{}:{:#x}", module.path, function.start),
                function.start,
                &extents,
                bias,
            )
            .map_err(|error| LiftError(format!("{}: {error}", module.path)))?;
            if function.resumable {
                resumable.insert(decoded.start);
            }
            record_support(&module.path, bias, &decoded, &mut failures);
            functions.push(decoded);
        }
        for function in &module.dynamic_functions {
            let extents: Vec<_> = function
                .instructions
                .iter()
                .map(|instruction| (instruction.address, instruction.bytes.clone()))
                .collect();
            let Ok(decoded) = translator::decode_instruction_extents(
                format!("{}:{:#x}:dynamic", module.path, function.start),
                function.start,
                &extents,
                bias,
            ) else {
                continue;
            };
            if !decoded.instructions.is_empty()
                && decoded.instructions.len() <= 1_024
                && decoded.instructions.iter().all(|instruction| {
                    !matches!(
                        translator::instruction_support(instruction),
                        InstructionSupport::Invalid(_)
                    )
                })
            {
                functions.push(decoded);
            }
        }
    }
    functions.sort_by_key(|function| function.start);
    let unsupported = failures
        .into_iter()
        .map(|((module, name), (rip, count))| Unsupported {
            module,
            rip,
            name,
            count,
        })
        .collect();
    Ok(Translation {
        functions,
        resumable,
        entry: entry.ok_or_else(|| LiftError("lift input has no main executable".to_owned()))?,
        unsupported,
    })
}

fn record_support(
    module: &str,
    bias: u64,
    function: &DecodedFunction,
    failures: &mut BTreeMap<(String, String), (u64, u64)>,
) {
    for instruction in &function.instructions {
        let support = translator::instruction_support(instruction);
        let name = match support {
            InstructionSupport::Implemented => continue,
            InstructionSupport::NamedUnsupported(name) | InstructionSupport::Invalid(name) => name,
        };
        let rip = instruction.ip().saturating_sub(bias);
        let value = failures
            .entry((module.to_owned(), name))
            .or_insert((rip, 0));
        value.1 += 1;
    }
}
