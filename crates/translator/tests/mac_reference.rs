//! The Mac-only reference for arm64 semantics (docs/13 §2.4). The x86 sibling harnesses
//! (`host_compare`, `family_oracle`, `executed_*`) cannot run here — no x86, no Rosetta.
//! This test holds the three Mac references instead: the plan-defined values, the
//! `cmpxchg16b` specification plus a contention count, and the integer/flag/SIMD families
//! under UBSan with `-ffp-contract=off`. The default run checks the emitted text;
//! `PSXRS_LIFT_PROBE` compiles and runs the C harness.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const PROBE: &str = "PSXRS_LIFT_PROBE";
const CAS16_BASE: u64 = 0x1000;
const CASE_BASE: u64 = 0x2000;
const STRIDE: u64 = 0x100;
/// `lock cmpxchg16b [r14]`, bare (no prologue and no `ret`): the harness drives the registers and
/// memory directly, and the function ends by tail-calling `lx_dispatch`, which the harness defines.
const CAS16: &[u8] = &[0xf0, 0x49, 0x0f, 0xc7, 0x0e];

/// One instruction between the same loads and stores (host_compare.rs); the memory operand
/// `[rsi+0x10]` reads the third input, which the prologue also loads into `rcx`.
#[rustfmt::skip]
const PROLOGUE: &[u8] = &[
    0x48, 0x8b, 0x06,             // mov rax,[rsi]
    0x48, 0x8b, 0x56, 0x08,       // mov rdx,[rsi+8]
    0x48, 0x8b, 0x4e, 0x10,       // mov rcx,[rsi+0x10]
];
#[rustfmt::skip]
const EPILOGUE: &[u8] = &[
    0x48, 0x89, 0x86, 0x80, 0, 0, 0,       // mov [rsi+0x80],rax
    0x48, 0x89, 0x96, 0x88, 0, 0, 0,       // mov [rsi+0x88],rdx
    0x48, 0x89, 0x8e, 0x90, 0, 0, 0,       // mov [rsi+0x90],rcx
    0x0f, 0x92, 0x86, 0x98, 0, 0, 0,       // setb [rsi+0x98]
    0x0f, 0x90, 0x86, 0x99, 0, 0, 0,       // seto [rsi+0x99]
    0xc3,
];

/// One integer case: name, instruction bytes, the harness op (MUL/IMUL1/DIV/IDIV/IMUL2/IMUL3),
/// width, operand source (0 rcx/memory, 1 ah, 2 rax, 3 rdx) and the immediate for IMUL3.
struct Case {
    name: &'static str,
    bytes: &'static [u8],
    op: i32,
    w: i32,
    src: i32,
    imm: i64,
}

#[rustfmt::skip]
const CASES: &[Case] = &[
    Case { name: "mul cl", bytes: &[0xf6, 0xe1], op: 0, w: 8, src: 0, imm: 0 },
    Case { name: "imul cl", bytes: &[0xf6, 0xe9], op: 1, w: 8, src: 0, imm: 0 },
    Case { name: "mul ah", bytes: &[0xf6, 0xe4], op: 0, w: 8, src: 1, imm: 0 },
    Case { name: "imul byte [rsi+0x10]", bytes: &[0xf6, 0x6e, 0x10], op: 1, w: 8, src: 0, imm: 0 },
    Case { name: "mul cx", bytes: &[0x66, 0xf7, 0xe1], op: 0, w: 16, src: 0, imm: 0 },
    Case { name: "imul cx", bytes: &[0x66, 0xf7, 0xe9], op: 1, w: 16, src: 0, imm: 0 },
    Case { name: "mul ecx", bytes: &[0xf7, 0xe1], op: 0, w: 32, src: 0, imm: 0 },
    Case { name: "imul ecx", bytes: &[0xf7, 0xe9], op: 1, w: 32, src: 0, imm: 0 },
    Case { name: "mul dword [rsi+0x10]", bytes: &[0xf7, 0x66, 0x10], op: 0, w: 32, src: 0, imm: 0 },
    Case { name: "mul edx", bytes: &[0xf7, 0xe2], op: 0, w: 32, src: 3, imm: 0 },
    Case { name: "mul rcx", bytes: &[0x48, 0xf7, 0xe1], op: 0, w: 64, src: 0, imm: 0 },
    Case { name: "imul rcx", bytes: &[0x48, 0xf7, 0xe9], op: 1, w: 64, src: 0, imm: 0 },
    Case { name: "imul ax,cx", bytes: &[0x66, 0x0f, 0xaf, 0xc1], op: 4, w: 16, src: 0, imm: 0 },
    Case { name: "imul eax,ecx", bytes: &[0x0f, 0xaf, 0xc1], op: 4, w: 32, src: 0, imm: 0 },
    Case { name: "imul rax,rcx", bytes: &[0x48, 0x0f, 0xaf, 0xc1], op: 4, w: 64, src: 0, imm: 0 },
    Case { name: "imul ax,-7", bytes: &[0x66, 0x6b, 0xc1, 0xf9], op: 5, w: 16, src: 0, imm: -7 },
    Case { name: "imul eax,-7", bytes: &[0x6b, 0xc1, 0xf9], op: 5, w: 32, src: 0, imm: -7 },
    Case { name: "imul rax,-7", bytes: &[0x48, 0x6b, 0xc1, 0xf9], op: 5, w: 64, src: 0, imm: -7 },
    Case { name: "imul rax,-65536", bytes: &[0x48, 0x69, 0xc1, 0, 0, 0xff, 0xff], op: 5, w: 64,
        src: 0, imm: -65536 },
    Case { name: "div cl", bytes: &[0xf6, 0xf1], op: 2, w: 8, src: 0, imm: 0 },
    Case { name: "idiv cl", bytes: &[0xf6, 0xf9], op: 3, w: 8, src: 0, imm: 0 },
    Case { name: "div ah", bytes: &[0xf6, 0xf4], op: 2, w: 8, src: 1, imm: 0 },
    Case { name: "div byte [rsi+0x10]", bytes: &[0xf6, 0x76, 0x10], op: 2, w: 8, src: 0, imm: 0 },
    Case { name: "div cx", bytes: &[0x66, 0xf7, 0xf1], op: 2, w: 16, src: 0, imm: 0 },
    Case { name: "idiv cx", bytes: &[0x66, 0xf7, 0xf9], op: 3, w: 16, src: 0, imm: 0 },
    Case { name: "div ecx", bytes: &[0xf7, 0xf1], op: 2, w: 32, src: 0, imm: 0 },
    Case { name: "idiv ecx", bytes: &[0xf7, 0xf9], op: 3, w: 32, src: 0, imm: 0 },
    Case { name: "div dword [rsi+0x10]", bytes: &[0xf7, 0x76, 0x10], op: 2, w: 32, src: 0, imm: 0 },
    Case { name: "div eax", bytes: &[0xf7, 0xf0], op: 2, w: 32, src: 2, imm: 0 },
    Case { name: "div edx", bytes: &[0xf7, 0xf2], op: 2, w: 32, src: 3, imm: 0 },
    Case { name: "div rcx", bytes: &[0x48, 0xf7, 0xf1], op: 2, w: 64, src: 0, imm: 0 },
    Case { name: "idiv rcx", bytes: &[0x48, 0xf7, 0xf9], op: 3, w: 64, src: 0, imm: 0 },
];

fn bytes(instruction: &[u8]) -> Vec<u8> {
    [PROLOGUE, instruction, EPILOGUE].concat()
}

fn function(start: u64, instruction: &[u8]) -> translator::DecodedFunction {
    let code = bytes(instruction);
    decode_function("case", &code, start, start + code.len() as u64).unwrap()
}

/// A single instruction alone, no prologue: its lowering ends with `sync_state; return`.
fn bare(start: u64, instruction: &[u8]) -> translator::DecodedFunction {
    decode_function("bare", instruction, start, start + instruction.len() as u64).unwrap()
}

fn emitted(functions: &[translator::DecodedFunction]) -> String {
    emit_chunks(functions, &EmitOptions::default())
        .unwrap()
        .into_iter()
        .map(|chunk| chunk.c)
        .collect()
}

/// The C compiler: `PSXRS_CC`, else Apple's clang under `xcrun` (the arm64 compile needs the SDK).
fn compiler() -> Option<Command> {
    if let Some(cc) = std::env::var_os("PSXRS_CC") {
        let parts: Vec<String> = cc
            .to_string_lossy()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let mut cmd = Command::new(parts.first()?);
        cmd.args(&parts[1..]);
        return Some(cmd);
    }
    (cfg!(target_os = "macos")).then(|| {
        let mut cmd = Command::new("xcrun");
        cmd.arg("clang");
        cmd
    })
}

/// The emitted fixes hold the plan-defined values: the fixed selectors (Q-M7) and the delegation
/// of `rdtsc`/`rdtscp`/`cpuid` to the runner helpers (docs/13 §2.2 items 1-2).
#[test]
fn the_emitted_fixes_hold_the_plan_values() {
    let header = runtime_header();
    assert!(
        header.contains("lx_segment_selector(int n){return n==1?0x33:0x2b;}"),
        "{header}"
    );
    assert!(header.contains("uint64_t lx_tsc(void);"), "{header}");
    assert!(header.contains("uint64_t lx_tsc_aux(void);"), "{header}");
    assert!(header.contains("void lx_cpuid(uint32_t leaf,uint32_t subleaf,uint32_t out[4]);"));

    let rdtsc = emitted(&[bare(CASE_BASE, &[0x0f, 0x31])]);
    assert!(rdtsc.contains("lx_tsc()"), "{rdtsc}");
    assert!(!rdtsc.contains("__rdtsc"), "{rdtsc}");
    let rdtscp = emitted(&[bare(CASE_BASE, &[0x0f, 0x01, 0xf9])]);
    assert!(
        rdtscp.contains("lx_tsc()") && rdtscp.contains("lx_tsc_aux()"),
        "{rdtscp}"
    );
    let cpuid = emitted(&[bare(CASE_BASE, &[0x0f, 0xa2])]);
    assert!(cpuid.contains("lx_cpuid(("), "{cpuid}");
    assert!(!cpuid.contains("__cpuid_count"), "{cpuid}");

    let cas16 = emitted(&[bare(CAS16_BASE, CAS16)]);
    assert!(cas16.contains("lx_cas16("), "{cas16}");
}

/// The Mac reference: compile the standalone header, the lifted chunks and the harness with Apple
/// clang, then run every section (plan values, cmpxchg16b spec and contention, the families under
/// UBSan) and require zero sanitizer reports.
#[test]
fn the_mac_reference_holds() {
    if std::env::var_os(PROBE).is_none() {
        return;
    }
    let Some(mut cc) = compiler() else {
        println!("mac_reference: no C compiler found; skipped");
        return;
    };
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/mac-reference");
    std::fs::create_dir_all(&output).unwrap();
    let functions: Vec<_> = CASES
        .iter()
        .zip((0..).map(|index| CASE_BASE + index * STRIDE))
        .map(|(case, start)| function(start, case.bytes))
        .chain([bare(CAS16_BASE, CAS16)])
        .collect();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), emitted(&functions)).unwrap();
    std::fs::write(output.join("cases.h"), cases(&functions)).unwrap();
    std::fs::write(
        output.join("harness.c"),
        include_str!("data/mac_reference.c"),
    )
    .unwrap();

    let compile = cc
        .current_dir(&output)
        .args([
            "-std=c11",
            "-O2",
            "-fsanitize=undefined,float-cast-overflow",
        ])
        .args([
            "-fno-sanitize-recover=undefined,float-cast-overflow",
            "-ffp-contract=off",
        ])
        .args(["chunk.c", "harness.c", "-o", "mac_reference"])
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(output.join("mac_reference")).output().unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    print!("{stdout}");
    assert!(
        run.status.success(),
        "exit={} stderr={stderr}",
        run.status.code().unwrap_or(-1)
    );
    assert!(
        !stderr.contains("runtime error") && !stderr.contains("UndefinedBehaviorSanitizer"),
        "sanitizer reports: {stderr}"
    );
    for summary in [
        "plan=selectors-0x33-0x2b-tsc-24mhz-monotonic",
        "cmpxchg16b=spec-rows-6-wrong-0",
        "cmpxchg16b=lost-updates-0",
        "families=integer-cases-32-wrong-0",
        "simd=edge-random-no-halt",
        "nan=canonical-quiet-sign-kept",
    ] {
        assert!(stdout.contains(summary), "missing \"{summary}\": {stdout}");
    }
}

/// The arithmetic table the harness reads: name, function, op, width, operand source, immediate,
/// and the divide-fault address (the faulting instruction's ip).
fn cases(functions: &[translator::DecodedFunction]) -> String {
    let mut out = String::new();
    for (_, function) in CASES.iter().zip(functions.iter()) {
        out += &format!("void f_{:x}(Cpu *c);\n", function.start);
    }
    out += "static const Case cases[] = {\n";
    for (case, function) in CASES.iter().zip(functions.iter()) {
        let fault = function.start + PROLOGUE.len() as u64;
        out += &format!(
            "  {{\"{}\",f_{:x},{},{},{},{},0x{fault:x}ull}},\n",
            case.name, function.start, case.op, case.w, case.src, case.imm
        );
    }
    out += "};\n";
    out
}
