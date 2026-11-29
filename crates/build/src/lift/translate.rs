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

pub fn translate(program: &LiftProgram) -> Result<Translation, LiftError> {
    let mut functions = Vec::new();
    let mut resumable = BTreeSet::new();
    let mut failures = BTreeMap::<(String, String), (u64, u64)>::new();
    let mut entry = None;
    for (module_index, module) in program.modules.iter().enumerate() {
        let bias = module_bias(module_index)?;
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

fn module_bias(index: usize) -> Result<u64, LiftError> {
    u64::try_from(index)
        .ok()
        .and_then(|value| value.checked_mul(1 << 48))
        .ok_or_else(|| LiftError("module address space overflows".to_owned()))
}
