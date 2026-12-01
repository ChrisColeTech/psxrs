use crate::c_header::HEADER;
use crate::emit_class::{needs_fma, needs_fp};
use crate::emit_flow::{direct_call, indirect_call, indirect_jump, jump, sync_state};
use crate::lower::{Lowered, lower};
use crate::targets::continues_at;
use crate::{DecodedFunction, JumpTable, TranslateError};
use std::collections::{BTreeMap, BTreeSet};

pub fn runtime_header() -> String {
    format!(
        "{}{HEADER}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        crate::c_memory::MEMORY_HEADER,
        crate::c_simd::SIMD_HEADER,
        crate::c_fp_fast::FP_FAST_HEADER,
        crate::c_permute::PERMUTE_HEADER,
        crate::c_convert::CONVERT_HEADER,
        crate::c_fma_fast::FMA_FAST_HEADER,
        crate::c_integer_ext::INTEGER_EXT_HEADER,
        crate::c_lane_ext::LANE_EXT_HEADER,
        crate::c_remaining::REMAINING_HEADER,
        crate::c_crypto::header(),
        crate::c_x87::X87_HEADER,
        crate::c_x87_math::X87_MATH_HEADER
    )
}

pub(crate) fn emit_function(
    function: &DecodedFunction,
    starts: &BTreeSet<u64>,
    resumable: bool,
    traced: bool,
) -> Result<String, TranslateError> {
    let mut labels = crate::emit_resume::labels(function);
    let tables: BTreeMap<u64, JumpTable> = function
        .jump_tables()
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
        // A resumable function needs no state published per instruction: a nonlocal transfer (a
        // guest throw or longjmp) only starts inside a call, and every call already writes the
        // registers, flags and RIP back to `Cpu` (`emit_flow::sync_state`) before it runs.
        out.push_str(&crate::emit_trace::instruction(traced, instruction.ip()));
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
    // The next instruction can belong to another function, such as the rest of a split one.
    match (continues_at(function), function.instructions.last()) {
        (Some(end), Some(last)) => out.push_str(&jump(function, end, last.ip())),
        _ => out.push_str(&format!("{}return;", sync_state(function.end))),
    }
    out.push_str("\n}\n");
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
        Lowered::Code(code) | Lowered::Stop(code) => code,
        Lowered::Branch { condition, target } => {
            let jump = jump(function, target, ip);
            condition.map_or(jump.clone(), |cc| format!("if(lx_cond(&F,{cc})){{{jump}}}"))
        }
        Lowered::Call(target) => {
            direct_call(target, ip, next_ip, starts, function.start, resumable)
        }
        Lowered::Return(bytes) => format!(
            "{{uint64_t t=lx_load(c,r4,8);r4+={bytes};{}c->rip=t;return;}}",
            sync_state(ip)
        ),
        Lowered::IndirectJump(value) => indirect_jump(function, value, ip, table),
        Lowered::IndirectCall(value) => {
            indirect_call(value, ip, next_ip, function.start, resumable)
        }
        Lowered::ExpressionBranch { expression, target } => {
            format!("if({expression}){{{}}}", jump(function, target, ip))
        }
        Lowered::Unsupported(class, name) => format!(
            "{} lx_unsupported(c,0x{ip:x}ull,{class}); /* {name} */ return;",
            sync_state(ip)
        ),
    }
}
