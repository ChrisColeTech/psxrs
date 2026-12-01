use crate::DecodedFunction;

pub fn emit_function_table(functions: &[DecodedFunction]) -> String {
    let sorted = starts(functions);
    let mut out = String::from("#include \"psxrs_cpu.h\"\n");
    for start in &sorted {
        out.push_str(&format!("void f_{start:x}(Cpu *c);\n"));
    }
    out.push_str("void lx_dispatch(Cpu *c) { switch(c->rip) {\n");
    for start in sorted {
        out.push_str(&format!(
            "case 0x{start:x}ull: LX_TAIL return f_{start:x}(c);\n"
        ));
    }
    out.push_str("default: lx_unsupported(c,c->rip,6); return; } }\n");
    out
}

pub fn emit_function_declarations(functions: &[DecodedFunction]) -> String {
    starts(functions)
        .into_iter()
        .map(|start| format!("void f_{start:x}(Cpu *c);\n"))
        .collect()
}

fn starts(functions: &[DecodedFunction]) -> Vec<u64> {
    let mut sorted: Vec<u64> = functions.iter().map(|function| function.start).collect();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
}
