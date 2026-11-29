use crate::c_header::HEADER;
use crate::emit_class::{needs_fma, needs_fp};
use crate::emit_flow::{direct_call, indirect_call, indirect_jump, jump, sync_state};
use crate::lower::{Lowered, lower};
use crate::{DecodedFunction, JumpTable, TranslateError, recognize_jump_tables};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct EmitOptions {
    pub functions_per_chunk: usize,
    pub resumable_functions: BTreeSet<u64>,
}

impl Default for EmitOptions {
    fn default() -> Self {
        Self {
            functions_per_chunk: 128,
            resumable_functions: BTreeSet::new(),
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
    let mut chunks = Vec::new();
    for (number, group) in functions.chunks(options.functions_per_chunk).enumerate() {
        let mut c = String::from("#include \"psxrs_cpu.h\"\n\n");
        for start in &starts {
            c.push_str(&format!("void f_{start:x}(Cpu *c);\n"));
        }
        c.push('\n');
        for function in group {
            c.push_str(&emit_function(
                function,
                &starts,
                options.resumable_functions.contains(&function.start),
            )?);
            c.push('\n');
        }
        chunks.push(Chunk {
            number,
            functions: group.iter().map(|function| function.start).collect(),
            c,
        });
    }
    Ok(chunks)
}

pub fn emit_function_table(functions: &[DecodedFunction]) -> String {
    let mut sorted: Vec<u64> = functions.iter().map(|function| function.start).collect();
    sorted.sort_unstable();
    let mut out = String::from("#include \"psxrs_cpu.h\"\n");
    for start in &sorted {
        out.push_str(&format!("void f_{start:x}(Cpu *c);\n"));
    }
    out.push_str("void lx_dispatch(Cpu *c) { switch(c->rip) {\n");
    for start in sorted {
        out.push_str(&format!("case 0x{start:x}ull: f_{start:x}(c); return;\n"));
    }
    out.push_str("default: lx_unsupported(c,c->rip,6); return; } }\n");
    out
}

pub fn runtime_header() -> String {
    format!(
        "{HEADER}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        crate::c_simd::SIMD_HEADER,
        crate::c_fp_fast::FP_FAST_HEADER,
        crate::c_permute::PERMUTE_HEADER,
        crate::c_convert::CONVERT_HEADER,
        crate::c_fma_fast::FMA_FAST_HEADER,
        crate::c_integer_ext::INTEGER_EXT_HEADER,
        crate::c_lane_ext::LANE_EXT_HEADER,
        crate::c_remaining::REMAINING_HEADER,
        crate::c_x87::X87_HEADER
    )
}

fn emit_function(
    function: &DecodedFunction,
    starts: &BTreeSet<u64>,
    resumable: bool,
) -> Result<String, TranslateError> {
    let mut labels = crate::emit_resume::labels(function);
    let tables: BTreeMap<u64, JumpTable> = recognize_jump_tables(function)
        .into_iter()
        .map(|table| (table.branch, table))
        .collect();
    labels.extend(
        tables
            .values()
            .flat_map(|table| table.targets.iter().copied())
            .filter(|target| function.start <= *target && *target < function.end),
    );
    if resumable {
        labels.extend(
            function
                .instructions
                .iter()
                .map(|instruction| instruction.ip()),
        );
    }
    let attribute = if function.instructions.iter().any(needs_fma) {
        "LX_FMA_FUNCTION "
    } else {
        ""
    };
    let mut out = format!("{attribute}void f_{:x}(Cpu *c) {{\n", function.start);
    out.push_str("uint64_t ");
    out.push_str(
        &(0..16)
            .map(|index| format!("r{index}=c->gpr[{index}]"))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("; LazyFlags F={.old=c->rflags,.width=64,.defined=0};");
    let has_fp = function.instructions.iter().any(needs_fp);
    out.push_str(&format!(
        "const int LX_HAS_FP={};uint32_t LX_MXCSR={};\n",
        has_fp as u8,
        if has_fp {
            "lx_mxcsr_enter(c)"
        } else {
            "UINT32_MAX"
        }
    ));
    if resumable {
        out.push_str(&crate::emit_resume::entry(function));
    }
    for instruction in &function.instructions {
        if labels.contains(&instruction.ip()) {
            out.push_str(&format!("L_{:x}:;\n", instruction.ip()));
        }
        if resumable {
            out.push_str(&crate::emit_resume::publish(instruction.ip()));
        }
        let lowered = lower(instruction)?;
        out.push_str(&emit_instruction(
            function,
            instruction.ip(),
            instruction.next_ip(),
            lowered,
            starts,
            tables.get(&instruction.ip()),
            resumable,
        ));
        out.push('\n');
    }
    out.push_str(&sync_state(function.end));
    out.push_str("return;\n}\n");
    Ok(out)
}

fn emit_instruction(
    function: &DecodedFunction,
    ip: u64,
    next_ip: u64,
    lowered: Lowered,
    starts: &BTreeSet<u64>,
    table: Option<&JumpTable>,
    resumable: bool,
) -> String {
    match lowered {
        Lowered::Code(code) => code,
        Lowered::Branch { condition, target } => {
            let jump = jump(function, target);
            condition.map_or(jump.clone(), |cc| format!("if(lx_cond(&F,{cc})){{{jump}}}"))
        }
        Lowered::Call(target) => direct_call(target, next_ip, starts, function.start, resumable),
        Lowered::Return => format!(
            "{{uint64_t t=lx_load(c,r4,8);r4+=8;{}c->rip=t;return;}}",
            sync_state(ip)
        ),
        Lowered::IndirectJump(value) => indirect_jump(function, value, ip, table),
        Lowered::IndirectCall(value) => {
            indirect_call(value, ip, next_ip, function.start, resumable)
        }
        Lowered::Unsupported(class, name) => format!(
            "{} lx_unsupported(c,0x{ip:x}ull,{class}); /* {name} */ return;",
            sync_state(ip)
        ),
    }
}
