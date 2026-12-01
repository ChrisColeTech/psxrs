use std::collections::{BTreeMap, BTreeSet};

use loader::LiftProgram;
use translator::{DecodedFunction, InstructionSupport};

use super::model::{LiftError, Unsupported};
use super::resume_points::{self, ResumeCounts};

pub struct Translation {
    pub functions: Vec<DecodedFunction>,
    /// Where the guest can continue inside a function, and what was found.
    pub resume_points: BTreeSet<u64>,
    pub resume: ResumeCounts,
    pub entry: u64,
    pub unsupported: Vec<Unsupported>,
    pub unlifted: super::model::UnliftedJumps,
}

pub fn translate(
    program: &LiftProgram,
    modules: &[relinker::ModuleManifest],
    exports: &[relinker::ExportManifest],
) -> Result<Translation, LiftError> {
    let mut functions = Vec::new();
    let mut demand_functions = Vec::new();
    let mut points = BTreeSet::new();
    let mut resume = ResumeCounts::default();
    let setjmps = resume_points::exported_setjmps(exports);
    let mut data = BTreeSet::new();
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
        let image_base = module.image_base.wrapping_add(bias);
        let code = resume_points::Module::new(module, bias, &setjmps);
        let found = &module.landing_pads;
        points.extend(found.pads.iter().map(|pad| pad.wrapping_add(bias)));
        resume.landing_pads += found.pads.len() as u64;
        resume.rejected_lsdas += found.rejected.len() as u64;
        resume.removed_lsdas += module.fde_signs.removed_lsdas;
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
            .map_err(|error| LiftError(format!("{}: {error}", module.path)))?
            .with_image(image_base, module.image.clone())
            .with_tables(tables(function, bias));
            code.add(&decoded, &mut points, &mut resume);
            record_support(&module.path, bias, &decoded, &mut failures);
            functions.push(decoded);
        }
        for function in &module.dynamic_functions {
            let extents: Vec<_> = function
                .instructions
                .iter()
                .map(|instruction| (instruction.address, instruction.bytes.clone()))
                .collect();
            let decoded = translator::decode_instruction_extents(
                format!("{}:{:#x}:dynamic", module.path, function.start),
                function.start,
                &extents,
                bias,
            )
            .map_err(|error| LiftError(format!("{} demand root: {error}", module.path)))?
            .with_image(image_base, module.image.clone())
            .with_tables(tables(function, bias));
            if function.in_code {
                code.add(&decoded, &mut points, &mut resume);
            } else {
                data.insert(decoded.start);
            }
            // Demand roots include relocation targets that may be data inside an executable
            // segment; an instruction they cannot lift becomes the named runtime trap
            // (`lx_unsupported`) rather than a build failure, so it stops a run only if reached.
            demand_functions.push(decoded);
        }
    }
    functions.sort_by_key(|function| function.start);
    demand_functions.sort_by_key(|function| function.start);
    functions.extend(demand_functions);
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
        unlifted: super::unlifted::count(&functions, &data),
        functions,
        resume_points: points,
        resume,
        entry: entry.ok_or_else(|| LiftError("lift input has no main executable".to_owned()))?,
        unsupported,
    })
}

/// The loader's tables for a function, at its relocated addresses.
fn tables(function: &loader::model::LiftFunction, bias: u64) -> Vec<translator::JumpTable> {
    function
        .tables
        .iter()
        .map(|table| translator::JumpTable {
            branch: table.jump.wrapping_add(bias),
            table: table.table.wrapping_add(bias),
            targets: table
                .targets
                .iter()
                .map(|target| target.wrapping_add(bias))
                .collect(),
        })
        .collect()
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
