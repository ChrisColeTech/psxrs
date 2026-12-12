use crate::c_header::HEADER;
use crate::emit_class::needs_fma;
use crate::emit_flow::{
    Flow, call_state, direct_call, indirect_call, indirect_jump, jump, sync_state,
};
use crate::flag_live::Record;
use crate::lower::{Lowered, lower};
use crate::targets::continues_at;
use crate::{DecodedFunction, JumpTable, TranslateError};
use std::collections::{BTreeMap, BTreeSet};

pub fn runtime_header() -> String {
    format!(
        "{}{HEADER}{}{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        crate::c_memory::MEMORY_HEADER,
        crate::c_access::ACCESS_HEADER,
        crate::c_watch::WATCH_HEADER,
        crate::c_mxcsr::MXCSR_HEADER,
        crate::c_vec_access::VEC_ACCESS_HEADER,
        crate::c_simd::SIMD_HEADER,
        crate::c_arm64_fp::ARM64_FP_HEADER,
        crate::c_fp_fast::FP_FAST_HEADER,
        crate::c_permute::PERMUTE_HEADER,
        crate::c_convert::CONVERT_HEADER,
        crate::c_fma_fast::FMA_FAST_HEADER,
        crate::c_integer_ext::INTEGER_EXT_HEADER,
        crate::c_lane_ext::LANE_EXT_HEADER,
        crate::c_remaining::REMAINING_HEADER,
        crate::c_crypto::header(),
        crate::c_f80::F80_HEADER,
        crate::c_f80_convert::F80_CONVERT_HEADER,
        crate::c_f80_mul::F80_MUL_HEADER,
        crate::c_f80_math::F80_MATH_HEADER,
        crate::c_x87::X87_HEADER,
        crate::c_x87_math::X87_MATH_HEADER,
        crate::c_x87_soft::X87_SOFT_HEADER,
        crate::c_x87_soft_math::X87_SOFT_MATH_HEADER
    )
}

pub(crate) fn emit_function(
    function: &DecodedFunction,
    starts: &BTreeSet<u64>,
    resume_points: &BTreeSet<u64>,
    traced: bool,
    exact_flags: bool,
    hooks: &BTreeMap<u64, crate::emit_hook::Hook>,
) -> Result<String, TranslateError> {
    let mut labels = crate::emit_resume::labels(function);
    labels.extend(crate::emit_hook::labels(function, hooks));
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
    let points = crate::resume::points_in(function, resume_points);
    labels.extend(&points);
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
    out.push_str("; LazyFlags F={.old=c->rflags,.width=64,.defined=0};\n");
    if !points.is_empty() {
        out.push_str(&crate::emit_resume::entry(&points));
    }
    let lowered = function
        .instructions
        .iter()
        .map(lower)
        .collect::<Result<Vec<_>, _>>()?;
    // A traced function publishes every flag at every instruction, so it keeps them all.
    let exact = exact_flags || traced;
    let records = if traced {
        vec![Record::Full; lowered.len()]
    } else {
        crate::flag_live::records(function, &lowered, &tables, exact)
    };
    let flow = Flow {
        starts,
        abi: !exact,
    };
    for ((instruction, lowered), record) in function.instructions.iter().zip(lowered).zip(records) {
        if labels.contains(&instruction.ip()) {
            out.push_str(&format!("L_{:x}:;\n", instruction.ip()));
        }
        // No state is published per instruction: a nonlocal transfer (a guest throw or longjmp)
        // only starts inside a call, and every call already writes the registers, flags and RIP
        // back to `Cpu` (`emit_flow::sync_state`) before it runs.
        out.push_str(&crate::emit_trace::instruction(traced, instruction.ip()));
        out.push_str(&crate::emit_hook::call(function, hooks, instruction.ip()));
        let lowered = match lowered {
            Lowered::Code(code) => Lowered::Code(crate::flag_live::apply(code, record)),
            other => other,
        };
        out.push_str(&emit_instruction(
            function,
            instruction.ip(),
            instruction.next_ip(),
            lowered,
            &flow,
            tables.get(&instruction.ip()),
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
    flow: &Flow,
    table: Option<&JumpTable>,
) -> String {
    match lowered {
        Lowered::Code(code) | Lowered::Stop(code) => code,
        Lowered::Branch { condition, target } => {
            let jump = jump(function, target, ip);
            condition.map_or(jump.clone(), |cc| format!("if(lx_cond(&F,{cc})){{{jump}}}"))
        }
        Lowered::Call(target) => direct_call(target, ip, next_ip, flow),
        Lowered::Return(bytes) => {
            // A return that also drops bytes leaves rsp above what its caller expects.
            let slot = if bytes > 8 { "c->return_slot=r4;" } else { "" };
            format!(
                "{{{slot}uint64_t t=lx_load(c,r4,8);r4+={bytes};{}c->rip=t;return;}}",
                call_state(ip, flow.abi)
            )
        }
        Lowered::IndirectJump(value) => indirect_jump(function, value, ip, table),
        Lowered::IndirectCall(value) => indirect_call(value, ip, next_ip, flow.abi),
        Lowered::ExpressionBranch { expression, target } => {
            format!("if({expression}){{{}}}", jump(function, target, ip))
        }
        Lowered::Unsupported(class, name) => format!(
            "{} lx_unsupported(c,0x{ip:x}ull,{class}); /* {name} */ return;",
            sync_state(ip)
        ),
    }
}
