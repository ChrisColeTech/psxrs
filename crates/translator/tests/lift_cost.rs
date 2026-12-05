#![allow(clippy::unwrap_used)]

//! Writes the lifted cost workloads (W-LIFT4) for timing: `lift_cost.s` is mixed loops, and
//! `lift_forms.s` is one instruction a loop. Each is assembled into the `.bin` beside it.
//! Compiling and timing are left to the caller, which interleaves the versions it compares.
//! `PSXRS_LIFT_COST=<folder>` chooses where the C goes (`lift_forms` in a folder of its own);
//! without it, only that every function lifts is checked. With it, a form that this version
//! cannot lower is kept as the stop it lowers to, so that an old version can be timed too.

use std::fmt::Write as _;
use std::path::PathBuf;

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const START: u64 = 0x1000;
const STEP: usize = 256;

/// The functions' addresses and their C.
fn lifted(code: &[u8]) -> (Vec<u64>, String) {
    let functions: Vec<_> = (START..)
        .step_by(STEP)
        .zip(code.chunks(STEP))
        .map(|(start, bytes)| {
            let length = bytes.iter().rposition(|byte| *byte != 0xcc).unwrap() + 1;
            let end = start + length as u64;
            decode_function("cost", &bytes[..length], start, end).unwrap()
        })
        .collect();
    let chunks = emit_chunks(&functions, &EmitOptions::default()).unwrap();
    let text = chunks.into_iter().map(|chunk| chunk.c).collect();
    (functions.iter().map(|f| f.start).collect(), text)
}

fn check(code: &[u8], count: usize, folder: &str, harness: (&str, &str)) {
    let (starts, text) = lifted(code);
    assert_eq!(starts.len(), count);
    let Some(root) = std::env::var_os("PSXRS_LIFT_COST") else {
        assert_eq!(text.matches("lx_unsupported(").count(), 0);
        return;
    };
    let folder = PathBuf::from(root).join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut table = String::new();
    for start in &starts {
        writeln!(table, "void f_{start:x}(Cpu *c);").unwrap();
    }
    table += "static void (*const functions[])(Cpu *) = {";
    for start in &starts {
        write!(table, "f_{start:x},").unwrap();
    }
    table += "};\n";
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write("psxrs_cpu.h", &runtime_header());
    write("chunk.c", &text);
    write(harness.0, &table);
    write("harness.c", harness.1);
    // W-ABI: a package's header and its out-of-line runtime, to compile with `LX_GUEST_LINKED`
    // (the harness defines `lx_guest_base` and `lx_guest_bound` itself)
    write("package_cpu.h", &translator::package_header().unwrap());
    write("psxrs_runtime.c", &translator::package_runtime().unwrap());
}

#[test]
fn the_cost_workloads_lift() {
    let loops = include_bytes!("data/lift_cost.bin");
    let header = ("lift_cost.h", include_str!("data/lift_cost.c"));
    check(loops, 10, "", header);
    let forms = include_bytes!("data/lift_forms.bin");
    let header = ("lift_forms.h", include_str!("data/lift_forms.c"));
    check(forms, 50, "lift_forms", header);
}
