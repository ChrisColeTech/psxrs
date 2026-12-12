//! Grouping emitted functions into C files. A chunk closes at `functions_per_chunk` functions or
//! before its C would pass `chunk_bytes`; a function of `big_function_bytes` or more gets a chunk of
//! its own, so no compile unit is far larger than the budget (docs/07 F4). A budget of zero keeps
//! the count-only grouping.

use std::collections::{BTreeMap, BTreeSet};

use crate::emit::emit_function;
use crate::emit_hook::Hook;
use crate::{DecodedFunction, TranslateError};

#[derive(Clone, Debug)]
pub struct EmitOptions {
    pub functions_per_chunk: usize,
    pub chunk_bytes: usize,
    pub big_function_bytes: usize,
    /// Where the guest can continue inside a function (`resume_owners`).
    pub resume_points: BTreeSet<u64>,
    pub traced_functions: BTreeSet<u64>,
    pub declarations_per_chunk: bool,
    /// Every call and return publishes every status flag, as before flag liveness (`flag_live.rs`):
    /// the exact mode a title is compared against. Off, they follow the SysV ABI.
    pub exact_flags: bool,
    /// Host hooks at guest instructions (`emit_hook.rs`), from a title's checked patch table.
    pub hooks: BTreeMap<u64, Hook>,
}

impl Default for EmitOptions {
    fn default() -> Self {
        Self {
            functions_per_chunk: 128,
            chunk_bytes: 0,
            big_function_bytes: 0,
            resume_points: BTreeSet::new(),
            traced_functions: BTreeSet::new(),
            declarations_per_chunk: true,
            exact_flags: false,
            hooks: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Chunk {
    pub number: usize,
    pub functions: Vec<u64>,
    pub c: String,
}

pub fn emit_chunks(
    functions: &[DecodedFunction],
    options: &EmitOptions,
) -> Result<Vec<Chunk>, TranslateError> {
    if options.functions_per_chunk == 0 {
        return Err(TranslateError::new(
            0,
            "chunk",
            "functions_per_chunk is zero",
        ));
    }
    let starts: BTreeSet<u64> = functions.iter().map(|function| function.start).collect();
    let mut prologue = String::from("#include \"psxrs_cpu.h\"\n\n");
    if options.declarations_per_chunk {
        for start in &starts {
            prologue.push_str(&format!("void f_{start:x}(Cpu *c);\n"));
        }
    }
    prologue.push('\n');
    let mut chunks = Vec::new();
    let mut open = Vec::new();
    let mut body = String::new();
    for function in functions {
        let mut c = emit_function(
            function,
            &starts,
            &options.resume_points,
            options.traced_functions.contains(&function.start),
            options.exact_flags,
            &options.hooks,
        )?;
        c.push('\n');
        let big = options.big_function_bytes > 0 && c.len() >= options.big_function_bytes;
        let over = options.chunk_bytes > 0 && body.len() + c.len() > options.chunk_bytes;
        if !open.is_empty() && (big || over || open.len() == options.functions_per_chunk) {
            close(&mut chunks, &prologue, &mut open, &mut body);
        }
        open.push(function.start);
        body.push_str(&c);
        if big {
            close(&mut chunks, &prologue, &mut open, &mut body);
        }
    }
    if !open.is_empty() {
        close(&mut chunks, &prologue, &mut open, &mut body);
    }
    Ok(chunks)
}

fn close(chunks: &mut Vec<Chunk>, prologue: &str, open: &mut Vec<u64>, body: &mut String) {
    let mut c = String::with_capacity(prologue.len() + body.len());
    c.push_str(prologue);
    c.push_str(body);
    chunks.push(Chunk {
        number: chunks.len(),
        functions: std::mem::take(open),
        c,
    });
    body.clear();
}
