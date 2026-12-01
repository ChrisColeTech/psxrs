#![allow(clippy::unwrap_used)]

//! Locked instructions from several threads at once (W-LIFT3): guest threads are host threads that
//! run in parallel, so a locked update must be one atomic operation on the host too. Each case is
//! one lifted instruction that four threads run on the same memory (`data/locked_updates.c`).
//! The default run checks the emitted text; `PSXRS_LIFT_PROBE` compiles and runs the cases.

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];

/// Name, bytes, what the threads do, and the operand's width (-1: `btc`, which takes an index).
/// The operand is `[r14]`, the register `rcx`.
#[rustfmt::skip]
const CASES: &[(&str, &[u8], &str, i32)] = &[
    ("lock inc word", &[0x66, 0xf0, 0x41, 0xff, 0x06], "UP", 2),
    ("lock inc dword", &[0xf0, 0x41, 0xff, 0x06], "UP", 4),
    ("lock dec qword", &[0xf0, 0x49, 0xff, 0x0e], "DOWN", 8),
    ("lock add dword,1", &[0xf0, 0x41, 0x83, 0x06, 0x01], "UP", 4),
    ("lock sub byte,1", &[0xf0, 0x41, 0x80, 0x2e, 0x01], "DOWN", 1),
    ("lock xadd dword,ecx", &[0xf0, 0x41, 0x0f, 0xc1, 0x0e], "UP", 4),
    ("lock xadd qword,rcx", &[0xf0, 0x49, 0x0f, 0xc1, 0x0e], "UP", 8),
    ("lock xor dword,ecx", &[0xf0, 0x41, 0x31, 0x0e], "TOGGLE", 4),
    ("lock btc dword,ecx", &[0xf0, 0x41, 0x0f, 0xbb, 0x0e], "TOGGLE", -1),
    ("xchg qword,rcx", &[0x49, 0x87, 0x0e], "SWAP", 8),
    ("lock cmpxchg dword,ecx", &[0xf0, 0x41, 0x0f, 0xb1, 0x0e], "REPLACE", 4),
    ("lock cmpxchg qword,rcx", &[0xf0, 0x49, 0x0f, 0xb1, 0x0e], "REPLACE", 8),
    ("lock cmpxchg16b", &[0xf0, 0x49, 0x0f, 0xc7, 0x0e], "REPLACE16", 8),
];

fn emitted() -> String {
    let functions: Vec<_> = (0x1000..)
        .step_by(0x100)
        .zip(CASES)
        .map(|(start, case)| {
            decode_function(case.0, case.1, start, start + case.1.len() as u64).unwrap()
        })
        .collect();
    let chunks = emit_chunks(&functions, &EmitOptions::default()).unwrap();
    chunks.into_iter().map(|chunk| chunk.c).collect()
}

#[test]
fn every_locked_case_is_one_atomic_operation() {
    let text = emitted();
    let bodies: Vec<_> = text
        .split("void f_")
        .filter(|part| part.contains('{'))
        .collect();
    assert_eq!(bodies.len(), CASES.len());
    for (body, case) in bodies.iter().zip(CASES) {
        assert!(body.contains("lx_cas"), "{}: {body}", case.0);
        assert!(!body.contains("lx_store("), "{}: {body}", case.0);
    }
}

#[test]
fn no_update_is_lost_between_threads() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/locked-updates");
    std::fs::create_dir_all(&output).unwrap();
    let mut table = String::from("static const Case cases[] = {\n");
    for (start, case) in (0x1000..).step_by(0x100).zip(CASES) {
        let (name, code, kind, bytes) = case;
        let end = start + code.len();
        table = format!("void f_{start:x}(Cpu *c);\n{table}");
        table += &format!("{{\"{name}\",f_{start:x},{kind},{bytes},0x{end:x}}},\n");
    }
    let write = |name: &str, text: &str| std::fs::write(output.join(name), text).unwrap();
    write("psxrs_cpu.h", &runtime_header());
    write("chunk.c", &emitted());
    write("locked_cases.h", &format!("{table}}};\n"));
    write("harness.c", include_str!("data/locked_updates.c"));
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args(FLAGS)
        .args(["chunk.c", "harness.c", "-o", "locked_updates.exe"])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&compile.stderr);
    assert!(compile.status.success(), "{errors}");
    let run = Command::new(output.join("locked_updates.exe"))
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&run.stdout);
    println!("{report}");
    let summary = format!("cases={} wrong=0 stopped=0", CASES.len());
    assert!(
        run.status.success() && report.contains(&summary),
        "{report}"
    );
}
