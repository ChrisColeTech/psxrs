use std::path::{Path, PathBuf};

use loader::LiftProgram;
use translator::{EmitOptions, emit_chunks, emit_function_declarations, emit_function_table};

use super::model::LiftError;
use super::translate::Translation;

pub struct Generated {
    pub sources: Vec<PathBuf>,
    pub header: Vec<u8>,
    pub chunks: u64,
}

pub fn write(
    root: &Path,
    program: &LiftProgram,
    translation: &Translation,
) -> Result<Generated, LiftError> {
    let generated = root.join("generated");
    std::fs::create_dir_all(&generated)?;
    let mut header = translator::runtime_header();
    header.push_str(&emit_function_declarations(&translation.functions));
    std::fs::write(root.join("psxrs_cpu.h"), header.as_bytes())?;
    let options = EmitOptions {
        functions_per_chunk: 128,
        resumable_functions: translation.resumable.clone(),
        declarations_per_chunk: false,
    };
    let chunks = emit_chunks(&translation.functions, &options)
        .map_err(|error| LiftError(error.to_string()))?;
    let mut sources = Vec::with_capacity(chunks.len() + 1);
    for chunk in &chunks {
        let path = generated.join(format!("chunk_{:05}.c", chunk.number));
        std::fs::write(&path, chunk.c.as_bytes())?;
        sources.push(path);
    }
    let table = generated.join("functions.c");
    std::fs::write(&table, emit_function_table(&translation.functions))?;
    sources.push(table);
    std::fs::write(
        root.join("runner.c"),
        runner(program, translation.entry).as_bytes(),
    )?;
    Ok(Generated {
        sources,
        header: header.into_bytes(),
        chunks: chunks.len() as u64,
    })
}

fn runner(program: &LiftProgram, entry: u64) -> String {
    let unresolved = program
        .modules
        .iter()
        .flat_map(|module| &module.imports)
        .next()
        .map(|import| format!("{}:{}", import.library, import.nid))
        .unwrap_or_else(|| "none".to_owned());
    format!(
        "#include \"psxrs_cpu.h\"\n#include <stdio.h>\n#include <stdlib.h>\n\
         int main(void){{const uint64_t n=268435456;uint8_t*m=calloc(1,n);if(!m)return 2;\
         Cpu c={{0}};c.memory_base=(uint64_t)(uintptr_t)m;c.memory_size=n;c.stack_base=n-0x100000;\
         c.stack_size=0x100000;c.gpr[4]=n-16;c.rip=0x{entry:x}ull;c.mxcsr=0x1f80;\
         lx_dispatch(&c);if(c.halted){{fprintf(stderr,\"unresolved HLE import {unresolved}; \
         rip=0x%llx class=%u\\n\",(unsigned long long)c.unsupported_address,c.unsupported_class);\
         free(m);return 1;}}free(m);return 0;}}\n"
    )
}
