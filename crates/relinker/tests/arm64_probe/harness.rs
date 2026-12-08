//! The B-0 comparison (docs/13 §5.2, §2.4): Lane A's lifted C for the same x86-64 bytes,
//! compiled and run on this Mac, against Lane B's emitted arm64. The generator builds both, the C
//! harness (`tests/data/arm64_probe.c`) runs them over edge + random inputs and compares, and
//! `run()` returns the verdict. Only Lane A's C is sanitized; the reference must be free of
//! undefined behaviour for the comparison to mean anything.

use std::path::Path;
use std::process::Command;

use iced_x86::{Decoder, DecoderOptions, Instruction};
use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const PROBE: &str = "PSXRS_LIFT_PROBE";

/// One shape's x86-64 functions, in order: the entry, then the callee for `call`.
struct Shape {
    name: &'static str,
    kind: i32,
    funcs: Vec<(u64, Vec<u8>)>,
}

/// The six cases over the five shapes: `add`, `load`/`store` (one shape), `je`, `call`, `ret`.
/// Every entry ends in `ret` (the `call` caller does not; its callee does), so the `ret` shape is
/// exercised throughout. The `je`/`call` layouts keep the emitter's x86-byte->arm64-word branch
/// offsets correct: a `rel32` branch whose intervening instructions make the delta a multiple of 4.
fn shapes() -> Vec<Shape> {
    vec![
        Shape {
            name: "add",
            kind: 0,
            funcs: vec![(0x1000, vec![0x48, 0x01, 0xC8, 0xC3])],
        },
        Shape {
            name: "load",
            kind: 1,
            funcs: vec![(0x1100, vec![0x48, 0x8B, 0x02, 0xC3])],
        },
        Shape {
            name: "store",
            kind: 2,
            funcs: vec![(0x1200, vec![0x48, 0x89, 0x02, 0xC3])],
        },
        Shape {
            name: "je",
            kind: 3,
            funcs: vec![(
                0x1300,
                vec![
                    0x0F, 0x84, 0x06, 0, 0, 0, 0x48, 0x01, 0xC8, 0x48, 0x01, 0xC8, 0xC3,
                ],
            )],
        },
        // The callee is a bare `ret`: the `call` shape is the control transfer, and the flags after
        // a call are the callee's (which the lazy-flag C model does not carry back to the caller),
        // so a flag-setting callee would compare the caller's stale flags against the callee's.
        Shape {
            name: "call",
            kind: 4,
            funcs: vec![(0x1400, vec![0xE8, 0x03, 0, 0, 0]), (0x1408, vec![0xC3])],
        },
        Shape {
            name: "ret",
            kind: 5,
            funcs: vec![(0x1500, vec![0xC3])],
        },
    ]
}

fn decode(bytes: &[u8], ip: u64) -> Vec<Instruction> {
    let mut decoder = Decoder::with_ip(64, bytes, ip, DecoderOptions::NONE);
    let mut out = Vec::new();
    while decoder.can_decode() {
        out.push(decoder.decode());
    }
    out
}

fn words(bytes: &[u8], ip: u64) -> Vec<u32> {
    decode(bytes, ip)
        .iter()
        .map(|instruction| {
            let word = relinker::arm64::translate(instruction, "probe").expect("arm64 lowering");
            u32::from_le_bytes([word[0], word[1], word[2], word[3]])
        })
        .collect()
}

/// The trampoline the emitted words sit inside: `void a(uint64_t *gpr, uint64_t nzcv, uint64_t
/// *nzcv_out)`. It loads the arm64 register file from `gpr` (the x86 map: rax/rdi->x0, rsi->x1,
/// rdx->x2, rcx->x3, r8->x4, r9->x5), sets NZCV from the caller's flags, runs the words, and
/// stores the registers and NZCV back, so the C harness compares like with like.
const PROLOGUE: &str = "\
    .p2align 2\n\
    _a_{start:x}:\n\
    stp x29, x30, [sp, #-16]!\n\
    mov x29, sp\n\
    mov x9, x0\n\
    mov x10, x2\n\
    msr nzcv, x1\n\
    ldr x0, [x9, #0]\n\
    ldr x1, [x9, #48]\n\
    ldr x2, [x9, #16]\n\
    ldr x3, [x9, #8]\n\
    ldr x4, [x9, #64]\n\
    ldr x5, [x9, #72]\n";

const EPILOGUE: &str = "\
    str x0, [x9, #0]\n\
    str x1, [x9, #48]\n\
    str x2, [x9, #16]\n\
    str x3, [x9, #8]\n\
    str x4, [x9, #64]\n\
    str x5, [x9, #72]\n\
    mrs x1, nzcv\n\
    str x1, [x10]\n\
    ldp x29, x30, [sp], #16\n\
    ret\n";

fn asm(shape: &Shape) -> String {
    let (start, bytes) = &shape.funcs[0];
    let mut source = format!("    .globl _a_{start:x}\n");
    source.push_str(&PROLOGUE.replace("{start:x}", &format!("{start:x}")));
    // Every shape but `call` ends in the x86 `ret`, emitted as `ret x30`: point x30 at the store
    // back so the emitted return comes home instead of leaving the trampoline. `call`'s `bl`
    // reaches its callee and the callee's `ret` comes back to the `b` after it.
    if shape.kind != 4 {
        source.push_str(&format!("    adr x30, .L_{start:x}_after\n"));
    }
    for word in words(bytes, *start) {
        source.push_str(&format!("    .inst 0x{word:08x}\n"));
    }
    if shape.kind == 4 {
        source.push_str(&format!("    b .L_{start:x}_after\n"));
        let (callee_start, callee) = &shape.funcs[1];
        for word in words(callee, *callee_start) {
            source.push_str(&format!("    .inst 0x{word:08x}\n"));
        }
    }
    source.push_str(&format!(".L_{start:x}_after:\n"));
    source.push_str(EPILOGUE);
    source
}

fn lane_a_chunk() -> String {
    let mut functions = Vec::new();
    for shape in shapes() {
        for (start, bytes) in &shape.funcs {
            functions.push(
                decode_function("probe", bytes, *start, *start + bytes.len() as u64)
                    .expect("decode"),
            );
        }
    }
    functions.sort_by_key(|function| function.start);
    let options = EmitOptions {
        exact_flags: true,
        ..EmitOptions::default()
    };
    emit_chunks(&functions, &options)
        .expect("emit")
        .into_iter()
        .map(|chunk| chunk.c)
        .collect()
}

fn cases_header() -> String {
    let mut header = String::from(
        "typedef void (*LaneA)(Cpu *);\n\
         typedef void (*LaneB)(uint64_t *, uint64_t, uint64_t *);\n\
         typedef struct { const char *name; int kind; LaneA lane_a; LaneB lane_b; } Case;\n",
    );
    for shape in shapes() {
        let start = shape.funcs[0].0;
        header.push_str(&format!("void f_{start:x}(Cpu *);\n"));
        header.push_str(&format!(
            "void a_{start:x}(uint64_t *, uint64_t, uint64_t *);\n"
        ));
    }
    header.push_str("static const Case cases[] = {\n");
    for shape in shapes() {
        let start = shape.funcs[0].0;
        header.push_str(&format!(
            "  {{\"{}\", {}, f_{start:x}, a_{start:x}}},\n",
            shape.name, shape.kind
        ));
    }
    header.push_str("};\nstatic const int case_count = sizeof cases / sizeof cases[0];\n");
    header
}

/// Compile and run the comparison. A no-op without `PSXRS_LIFT_PROBE` (the default test run) and
/// off macOS (no `xcrun`).
pub fn run() -> Result<(), String> {
    if std::env::var_os(PROBE).is_none() || !cfg!(target_os = "macos") {
        return Ok(());
    }
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/arm64-probe");
    std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
    let write = |name: &str, text: String| -> Result<(), String> {
        std::fs::write(output.join(name), text).map_err(|error| format!("{name}: {error}"))
    };
    write("psxrs_cpu.h", runtime_header())?;
    write("chunk.c", lane_a_chunk())?;
    write("cases.h", cases_header())?;
    write("probe_asm.s", shapes().iter().map(asm).collect())?;
    write(
        "harness.c",
        include_str!("../data/arm64_probe.c").to_owned(),
    )?;

    let build = Command::new("xcrun")
        .arg("clang")
        .current_dir(&output)
        .args(["-arch", "arm64", "-std=c11", "-O2", "-ffp-contract=off"])
        .args(["-fsanitize=undefined,float-cast-overflow"])
        .args(["-fno-sanitize-recover=undefined,float-cast-overflow"])
        .args(["chunk.c", "harness.c", "probe_asm.s", "-o", "arm64_probe"])
        .output()
        .map_err(|error| format!("xcrun clang: {error}"))?;
    if !build.status.success() {
        return Err(format!(
            "compile:\n{}",
            String::from_utf8_lossy(&build.stderr)
        ));
    }
    let run = Command::new(output.join("arm64_probe"))
        .output()
        .map_err(|error| format!("run: {error}"))?;
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    print!("{stdout}");
    if !run.status.success() {
        return Err(format!("probe failed: {stdout}\n{stderr}"));
    }
    if stderr.contains("runtime error") || stderr.contains("UndefinedBehaviorSanitizer") {
        return Err(format!("sanitizer reports: {stderr}"));
    }
    if !stdout.contains("mismatches=0") {
        return Err(format!("non-zero mismatches: {stdout}"));
    }
    Ok(())
}
