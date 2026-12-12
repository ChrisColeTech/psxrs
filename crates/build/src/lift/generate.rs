use std::path::{Path, PathBuf};

use translator::{EmitOptions, emit_chunks, emit_function_declarations};

use super::model::LiftError;
use super::translate::Translation;
use crate::constants::compile;

pub struct Generated {
    pub sources: Vec<PathBuf>,
    pub header: Vec<u8>,
    /// The header's items, for the objects' keys (`cache::key`).
    pub index: translator::HeaderIndex,
    pub chunks: u64,
    /// The guest functions each chunk defines, in chunk order (what a part exports).
    pub functions: Vec<Vec<u64>>,
}

pub fn write(
    root: &Path,
    native: &relinker::NativePackage,
    translation: &Translation,
) -> Result<Generated, LiftError> {
    let generated = root.join("generated");
    std::fs::create_dir_all(&generated)?;
    let header = package_header()?;
    let index = translator::HeaderIndex::new(&header).map_err(LiftError)?;
    let declarations = emit_function_declarations(&translation.functions);
    std::fs::write(root.join(compile::FUNCTIONS_HEADER), declarations)?;
    std::fs::write(root.join("psxrs_cpu.h"), header.as_bytes())?;
    let space = native.manifest.runtime.guest;
    std::fs::write(
        root.join(super::runtime::SOURCE),
        super::runtime::source(space)?,
    )?;
    let options = EmitOptions {
        functions_per_chunk: compile::FUNCTIONS_PER_CHUNK,
        chunk_bytes: compile::CHUNK_BYTES,
        big_function_bytes: compile::BIG_FUNCTION_BYTES,
        resume_points: translation.resume_points.clone(),
        traced_functions: traced_functions()?,
        declarations_per_chunk: false,
        exact_flags: std::env::var_os(compile::EXACT_FLAGS_ENV).is_some(),
        hooks: super::title_hooks::hooks(
            &native.manifest.title_id,
            main_base(native),
            &translation.functions,
        ),
    };
    let chunks = emit_chunks(&translation.functions, &options)
        .map_err(|error| LiftError(error.to_string()))?;
    let mut sources = Vec::with_capacity(chunks.len() + 1);
    let boundary = native
        .manifest
        .runtime
        .boundary
        .as_ref()
        .map(|value| value.address);
    for chunk in &chunks {
        let path = generated.join(format!("chunk_{:05}.c", chunk.number));
        let mut source = chunk.c.clone();
        if let Some(address) = boundary.filter(|address| chunk.functions.contains(address)) {
            let function = format!("void f_{address:x}(Cpu *c) {{");
            let stop = format!(
                "{function}if(c->boundary_address==0x{address:x}ull){{c->boundary_hit=1;c->halted=2;return;}}"
            );
            source = source.replacen(&function, &stop, 1);
        }
        std::fs::write(&path, source.as_bytes())?;
        sources.push(path);
    }
    let table = generated.join(compile::DISPATCH_TABLE);
    std::fs::write(
        &table,
        super::runner::function_table(
            &translation.functions,
            &translation.resume_points,
            &native.manifest,
        ),
    )?;
    sources.push(table);
    write_modules(root, native)?;
    std::fs::write(
        root.join("runner.c"),
        super::runner::source(&native.manifest, translation.entry)?,
    )?;
    Ok(Generated {
        sources,
        header: header.into_bytes(),
        index,
        chunks: chunks.len() as u64,
        functions: chunks.into_iter().map(|chunk| chunk.functions).collect(),
    })
}

/// `psxrs_cpu.h` as a package has it: the translator's package header, then its functions.
pub fn package_header() -> Result<String, LiftError> {
    let header = translator::package_header().map_err(LiftError)?;
    Ok(format!(
        "{header}#include \"{}\"\n",
        compile::FUNCTIONS_HEADER
    ))
}

/// Where the main module is loaded (a title's patch table counts from it).
fn main_base(native: &relinker::NativePackage) -> u64 {
    let main = native.manifest.modules.iter().find(|module| module.main);
    main.map_or(0, |module| module.selected_base)
}

fn traced_functions() -> Result<std::collections::BTreeSet<u64>, LiftError> {
    let Some(value) = std::env::var_os("PSXRS_LIFT_INSTRUCTION_TRACE") else {
        return Ok(std::collections::BTreeSet::new());
    };
    let value = value
        .to_str()
        .ok_or_else(|| LiftError("PSXRS_LIFT_INSTRUCTION_TRACE is not UTF-8".to_owned()))?;
    let address = u64::from_str_radix(value.trim_start_matches("0x"), 16)
        .map_err(|error| LiftError(format!("PSXRS_LIFT_INSTRUCTION_TRACE: {error}")))?;
    Ok(std::collections::BTreeSet::from([address]))
}

fn write_modules(root: &Path, native: &relinker::NativePackage) -> Result<(), LiftError> {
    for file in native
        .files
        .iter()
        .filter(|file| file.name.starts_with("modules/"))
    {
        let path = root.join(&file.name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, &file.bytes)?;
    }
    Ok(())
}
