#![allow(clippy::unwrap_used)]

//! Writes the lifted cost workload (W-LIFT4) for timing: `data/lift_cost.s`, assembled into
//! `data/lift_cost.bin`. Compiling and timing are left to the caller, which interleaves the
//! versions it compares. `PSXRS_LIFT_COST=<folder>` chooses where the C goes; without it, only
//! that every function lifts is checked.

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const START: u64 = 0x1000;
const STEP: usize = 256;
const FUNCTIONS: usize = 10;

#[test]
fn the_cost_workload_lifts() {
    let code = include_bytes!("data/lift_cost.bin");
    let functions: Vec<_> = (START..)
        .step_by(STEP)
        .zip(code.chunks(STEP))
        .map(|(start, bytes)| {
            let length = bytes.iter().rposition(|byte| *byte != 0xcc).unwrap() + 1;
            let end = start + length as u64;
            decode_function("cost", &bytes[..length], start, end).unwrap()
        })
        .collect();
    assert_eq!(functions.len(), FUNCTIONS);
    let chunks = emit_chunks(&functions, &EmitOptions::default()).unwrap();
    let text: String = chunks.into_iter().map(|chunk| chunk.c).collect();
    assert_eq!(text.matches("lx_unsupported(").count(), 0);
    let Some(folder) = std::env::var_os("PSXRS_LIFT_COST") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write("psxrs_cpu.h", &runtime_header());
    write("chunk.c", &text);
    write("harness.c", include_str!("data/lift_cost.c"));
}
