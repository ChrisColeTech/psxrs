#![allow(clippy::unwrap_used)]

//! Multiplications, divisions and scalar vector moves against the host CPU (W-LIFT2). Each case
//! is one instruction between the same loads and stores; the harness (`data/host_compare.c`)
//! runs those bytes on the host and as lifted C over edge and random inputs. It compares rax,
//! rdx and rcx whole, three registers' 256 bits, a 16-byte store and, for the multiplications,
//! CF and OF (the divisions and moves define neither). A divide error must stop the run at the
//! instruction with the registers unchanged.
//! The default run checks the emitted text; with `PSXRS_LIFT_PROBE` the C is compiled and run
//! (it needs a host CPU with AVX).

use std::path::Path;
use std::process::Command;

use translator::{
    DecodedFunction, EmitOptions, decode_function_in_image, emit_chunks, runtime_header,
};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const BASE: u64 = 0x1000;
const STRIDE: u64 = 0x100;

#[rustfmt::skip]
const PROLOGUE: &[u8] = &[
    0x48, 0x8b, 0x06,             // mov rax,[rsi]
    0x48, 0x8b, 0x56, 0x08,       // mov rdx,[rsi+8]
    0x48, 0x8b, 0x4e, 0x10,       // mov rcx,[rsi+0x10]
    0xc5, 0xfe, 0x6f, 0x46, 0x20, // vmovdqu ymm0,[rsi+0x20]
    0xc5, 0xfe, 0x6f, 0x4e, 0x40, // vmovdqu ymm1,[rsi+0x40]
    0xc5, 0xfe, 0x6f, 0x56, 0x60, // vmovdqu ymm2,[rsi+0x60]
];

#[rustfmt::skip]
const EPILOGUE: &[u8] = &[
    0x48, 0x89, 0x86, 0x80, 0, 0, 0,       // mov [rsi+0x80],rax
    0x48, 0x89, 0x96, 0x88, 0, 0, 0,       // mov [rsi+0x88],rdx
    0x48, 0x89, 0x8e, 0x90, 0, 0, 0,       // mov [rsi+0x90],rcx
    0x0f, 0x92, 0x86, 0x98, 0, 0, 0,       // setb [rsi+0x98]
    0x0f, 0x90, 0x86, 0x99, 0, 0, 0,       // seto [rsi+0x99]
    0xc5, 0xfe, 0x7f, 0x86, 0xa0, 0, 0, 0, // vmovdqu [rsi+0xa0],ymm0
    0xc5, 0xfe, 0x7f, 0x8e, 0xc0, 0, 0, 0, // vmovdqu [rsi+0xc0],ymm1
    0xc5, 0xfe, 0x7f, 0x96, 0xe0, 0, 0, 0, // vmovdqu [rsi+0xe0],ymm2
    0xc5, 0xf8, 0x77,                      // vzeroupper (the fault handler resumes here)
    0xc3,
];

#[rustfmt::skip]
const CASES: &[(&str, &[u8])] = &[
    ("mul cl", &[0xf6, 0xe1]), ("imul cl", &[0xf6, 0xe9]),
    ("mul ah", &[0xf6, 0xe4]), ("imul byte [rsi+0x10]", &[0xf6, 0x6e, 0x10]),
    ("mul cx", &[0x66, 0xf7, 0xe1]), ("imul cx", &[0x66, 0xf7, 0xe9]),
    ("mul ecx", &[0xf7, 0xe1]), ("imul ecx", &[0xf7, 0xe9]),
    ("mul dword [rsi+0x10]", &[0xf7, 0x66, 0x10]), ("mul edx", &[0xf7, 0xe2]),
    ("mul rcx", &[0x48, 0xf7, 0xe1]), ("imul rcx", &[0x48, 0xf7, 0xe9]),
    ("imul ax,cx", &[0x66, 0x0f, 0xaf, 0xc1]), ("imul eax,ecx", &[0x0f, 0xaf, 0xc1]),
    ("imul rax,rcx", &[0x48, 0x0f, 0xaf, 0xc1]),
    ("imul ax,cx,-7", &[0x66, 0x6b, 0xc1, 0xf9]), ("imul eax,ecx,-7", &[0x6b, 0xc1, 0xf9]),
    ("imul rax,rcx,-7", &[0x48, 0x6b, 0xc1, 0xf9]),
    ("imul rax,rcx,-65536", &[0x48, 0x69, 0xc1, 0x00, 0x00, 0xff, 0xff]),
    ("div cl", &[0xf6, 0xf1]), ("idiv cl", &[0xf6, 0xf9]),
    ("div ah", &[0xf6, 0xf4]), ("div byte [rsi+0x10]", &[0xf6, 0x76, 0x10]),
    ("div cx", &[0x66, 0xf7, 0xf1]), ("idiv cx", &[0x66, 0xf7, 0xf9]),
    ("div ecx", &[0xf7, 0xf1]), ("idiv ecx", &[0xf7, 0xf9]),
    ("div dword [rsi+0x10]", &[0xf7, 0x76, 0x10]), ("div eax", &[0xf7, 0xf0]),
    ("div edx", &[0xf7, 0xf2]),
    ("div rcx", &[0x48, 0xf7, 0xf1]), ("idiv rcx", &[0x48, 0xf7, 0xf9]),
    ("vmovss xmm0,xmm1,xmm2", &[0xc5, 0xf2, 0x10, 0xc2]),
    ("vmovsd xmm0,xmm1,xmm2", &[0xc5, 0xf3, 0x10, 0xc2]),
    ("vmovss xmm0,xmm1,xmm2 (0x11)", &[0xc5, 0xf2, 0x11, 0xd0]),
    ("vmovsd xmm0,xmm1,xmm2 (0x11)", &[0xc5, 0xf3, 0x11, 0xd0]),
    ("vmovss xmm0,xmm0,xmm2", &[0xc5, 0xfa, 0x10, 0xc2]),
    ("vmovsd xmm0,xmm1,xmm0", &[0xc5, 0xf3, 0x10, 0xc0]),
    ("vmovss xmm0,[rsi+0x40]", &[0xc5, 0xfa, 0x10, 0x46, 0x40]),
    ("vmovsd xmm0,[rsi+0x40]", &[0xc5, 0xfb, 0x10, 0x46, 0x40]),
    ("vmovss [rsi+0x100],xmm1", &[0xc5, 0xfa, 0x11, 0x8e, 0x00, 0x01, 0x00, 0x00]),
    ("vmovsd [rsi+0x100],xmm1", &[0xc5, 0xfb, 0x11, 0x8e, 0x00, 0x01, 0x00, 0x00]),
    ("movss xmm0,xmm1", &[0xf3, 0x0f, 0x10, 0xc1]), ("movsd xmm0,xmm1", &[0xf2, 0x0f, 0x10, 0xc1]),
    ("movsd xmm0,[rsi+0x40]", &[0xf2, 0x0f, 0x10, 0x46, 0x40]),
    ("movsd [rsi+0x100],xmm1", &[0xf2, 0x0f, 0x11, 0x8e, 0x00, 0x01, 0x00, 0x00]),
    ("cmpeqsd xmm0,xmm1", &[0xf2, 0x0f, 0xc2, 0xc1, 0]),
    ("cmpltsd xmm0,[rsi+0x40]", &[0xf2, 0x0f, 0xc2, 0x46, 0x40, 1]),
    ("cmpunordsd xmm0,xmm1", &[0xf2, 0x0f, 0xc2, 0xc1, 3]),
    ("cmpnlesd xmm0,xmm1", &[0xf2, 0x0f, 0xc2, 0xc1, 6]),
    ("vmovd xmm0,ecx", &[0xc5, 0xf9, 0x6e, 0xc1]), ("vmovd ecx,xmm1", &[0xc5, 0xf9, 0x7e, 0xc9]),
    ("vmovq xmm0,rcx", &[0xc4, 0xe1, 0xf9, 0x6e, 0xc1]),
    ("vmovq xmm0,xmm1", &[0xc5, 0xfa, 0x7e, 0xc1]),
    ("vmovaps xmm0,xmm1", &[0xc5, 0xf8, 0x28, 0xc1]),
    ("vmovaps ymm0,ymm1", &[0xc5, 0xfc, 0x28, 0xc1]),
];

fn bytes(instruction: &[u8]) -> Vec<u8> {
    [PROLOGUE, instruction, EPILOGUE].concat()
}

fn function(start: u64, instruction: &[u8]) -> DecodedFunction {
    let code = bytes(instruction);
    let end = start + code.len() as u64;
    decode_function_in_image("case", &code, start, start, end).unwrap()
}

fn emitted(functions: &[DecodedFunction]) -> String {
    let chunks = emit_chunks(functions, &EmitOptions::default()).unwrap();
    chunks.into_iter().map(|chunk| chunk.c).collect()
}

fn line_of(name: &str, marker: &str) -> String {
    let case = CASES.iter().find(|case| case.0 == name).unwrap();
    let text = emitted(&[function(BASE, case.1)]);
    let line = text.lines().find(|line| line.contains(marker));
    assert!(line.is_some(), "{name}: {text}");
    line.unwrap().to_owned()
}

#[test]
fn the_emitted_text_has_each_corrected_form() {
    let byte = line_of("mul cl", "LX_MUL");
    assert!(!byte.contains("r2"), "AX takes the whole product: {byte}");
    for (name, marker) in [("mul ecx", "LX_MUL"), ("div ecx", "lx_unsupported")] {
        let line = line_of(name, marker);
        assert!(!line.contains("r0=(r0&~"), "rax is zero-extended: {line}");
        assert!(!line.contains("r2=(r2&~"), "rdx is zero-extended: {line}");
    }
    for name in ["div cx", "div ecx", "div rcx", "idiv cx", "idiv rcx"] {
        let line = line_of(name, "lx_unsupported");
        assert!(line.contains("if(fault){c->gpr[0]=r0;"), "{name}: {line}");
    }
    let signed = line_of("imul ecx", "LX_MUL");
    assert!(signed.contains("(__int128)p!="), "imul's CF: {signed}");
    line_of("movsd xmm0,xmm1", "lx_vec_move(c,0,0,1,0,8,0)");
    line_of(
        "cmpeqsd xmm0,xmm1",
        "lx_vec_compare(c,0,0,0,1,0,16,8,1,0,0)",
    );
    let scalar = line_of("vmovss xmm0,xmm1,xmm2", "lx_vec_from_u64");
    assert!(scalar.contains("v=lx_vec_u64(c,2)"), "{scalar}");
    assert!(scalar.contains("lx_vec_move(c,0,0,1,0,16,1)"), "{scalar}");
}

#[test]
fn the_lowerings_match_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let starts = (0..).map(|index| BASE + index * STRIDE);
    let functions: Vec<_> = CASES
        .iter()
        .zip(starts.clone())
        .map(|((_, instruction), start)| function(start, instruction))
        .collect();
    let mut prototypes = String::new();
    let mut table = String::from("static const Case cases[] = {\n");
    for ((name, instruction), start) in CASES.iter().zip(starts) {
        let code = bytes(instruction);
        let list: Vec<String> = code.iter().map(u8::to_string).collect();
        let resume = code.len() - 4;
        let flags = u8::from(name.contains("mul"));
        prototypes += &format!("void f_{start:x}(Cpu *c);\n");
        table += &format!(
            "{{\"{name}\",f_{start:x},0x{start:x},{flags},{},{},{resume},{{{}}}}},\n",
            PROLOGUE.len(),
            code.len(),
            list.join(",")
        );
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/executed-host-compare");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), runtime_header()).unwrap();
    std::fs::write(output.join("chunk.c"), emitted(&functions)).unwrap();
    std::fs::write(output.join("cases.h"), format!("{prototypes}{table}}};\n")).unwrap();
    std::fs::write(
        output.join("harness.c"),
        include_str!("data/host_compare.c"),
    )
    .unwrap();
    let executable = output.join("executed_host_compare.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args(["-std=gnu11", "-O2", "chunk.c", "harness.c", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&compile.stderr);
    assert!(compile.status.success(), "{errors}");
    let run = Command::new(&executable).output().unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{stdout}");
    let summary = format!("cases={} wrong=0", CASES.len());
    assert!(stdout.contains(&summary), "{stdout}");
}
