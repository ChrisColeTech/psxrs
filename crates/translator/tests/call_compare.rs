#![allow(clippy::unwrap_used)]

//! Calls, returns and jumps to other functions against the host CPU (W-LIFT4). Each case is one
//! short function that may call or jump to another (`data/call_compare.c`). The default run
//! checks the emitted returns; `PSXRS_LIFT_PROBE` compiles the cases with the lift's flags and
//! runs them on the host and as lifted C.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use translator::{
    EmitOptions, decode_function, emit_chunks, emit_function_declarations, emit_unwind,
    end_after_call, leaving_targets, resume_owners, runtime_header,
};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];
const START: u64 = 0x2_1000_0000;
const STEP: u64 = 0x100;
const LIMIT: Duration = Duration::from_secs(60);

/// How the harness treats a function (`Function.rule` in the C).
const CALLED: u8 = 0;
const ALL: u8 = 1;
/// The lifted caller does not see the flags its callee leaves.
const NO_FLAGS: u8 = 2;
const REPORTED: u8 = 3;
/// Its end is the next function's start, and that function is in the other chunk. Compared.
const RUNS_ON: u8 = 4;
/// Nothing is lifted at its end, so the lifted code stops there by address.
const STOPS: u8 = 5;
/// The function emitted with a point inside it, which is never used.
const RESUMABLE: &str = "resumable, runs on after call";
/// Its `setjmp` call is its first instruction but one, and returns to a point.
const LONGJMP: &str = "longjmp to its setjmp";

/// Name, rule, bytes, and for a direct transfer where its 32-bit displacement is and which
/// function it reaches. Functions 0 to 3 are the ones reached; `rax` and `[rdi]` hold 0's address.
type Function = (&'static str, u8, &'static [u8], Option<(usize, u64)>);
#[rustfmt::skip]
const FUNCTIONS: &[Function] = &[
    ("add eax,ecx; ret", CALLED, &[0x01, 0xc8, 0xc3], None),
    ("add eax,ecx; ret 16", CALLED, &[0x01, 0xc8, 0xc2, 16, 0], None),
    ("inc ebx; ret", CALLED, &[0xff, 0xc3, 0xc3], None),
    ("stc; ret", CALLED, &[0xf9, 0xc3], None),
    ("ret", ALL, &[0xc3], None),
    ("ret 0", ALL, &[0xc2, 0, 0], None),
    ("ret 8", ALL, &[0xc2, 8, 0], None),
    ("ret 0x100", ALL, &[0xc2, 0, 1], None),
    ("add eax,ecx; ret 24", ALL, &[0x01, 0xc8, 0xc2, 24, 0], None),
    // After each call: lea r15,[r15+1]; ret
    ("call", NO_FLAGS, &[0xe8, 0, 0, 0, 0, 0x4d, 0x8d, 0x7f, 1, 0xc3], Some((1, 0))),
    // push rcx; push rdx; call
    ("call, ret 16", NO_FLAGS, &[0x51, 0x52, 0xe8, 0, 0, 0, 0, 0x4d, 0x8d, 0x7f, 1, 0xc3],
        Some((3, 1))),
    ("call rax", NO_FLAGS, &[0xff, 0xd0, 0x4d, 0x8d, 0x7f, 1, 0xc3], None),
    ("call [rdi]", NO_FLAGS, &[0xff, 0x17, 0x4d, 0x8d, 0x7f, 1, 0xc3], None),
    // push rax; push rdx; call [rsp+8]; pop rdx; pop r8
    ("call [rsp+8]", NO_FLAGS, &[0x50, 0x52, 0xff, 0x54, 0x24, 8, 0x5a, 0x41, 0x58, 0x4d, 0x8d,
        0x7f, 1, 0xc3], None),
    // push rax; call [rsp]; pop r8: the address is read before the return address is pushed
    ("call [rsp]", NO_FLAGS, &[0x50, 0xff, 0x14, 0x24, 0x41, 0x58, 0x4d, 0x8d, 0x7f, 1, 0xc3],
        None),
    ("jmp to a function", ALL, &[0xe9, 0, 0, 0, 0], Some((1, 0))),
    ("jmp rax", ALL, &[0xff, 0xe0], None),
    ("jmp [rdi]", ALL, &[0xff, 0x27], None),
    // cmp ecx,0; je to a function; lea r15,[r15+1]; ret
    ("je to a function", ALL, &[0x83, 0xf9, 0, 0x0f, 0x84, 0, 0, 0, 0, 0x4d, 0x8d, 0x7f, 1,
        0xc3], Some((5, 0))),
    // call; mov r15,rbx; ret
    ("rbx changed by a callee", REPORTED, &[0xe8, 0, 0, 0, 0, 0x49, 0x89, 0xdf, 0xc3],
        Some((1, 2))),
    // clc; call; sbb edx,edx; ret
    ("carry set by a callee", REPORTED, &[0xf8, 0xe8, 0, 0, 0, 0, 0x19, 0xd2, 0xc3],
        Some((2, 3))),
    // push rcx; cmp eax,ecx, then pop r8; sbb edx,edx; ret: rsp and the flags carry over
    ("runs on after cmp", RUNS_ON, &[0x51, 0x39, 0xc8], None),
    ("pop r8; sbb edx,edx; ret", CALLED, &[0x41, 0x58, 0x19, 0xd2, 0xc3], None),
    ("runs on after call", RUNS_ON, &[0xe8, 0, 0, 0, 0], Some((1, 0))),
    ("add eax,ecx; ret", CALLED, &[0x01, 0xc8, 0xc3], None),
    ("runs on after call rax", RUNS_ON, &[0xff, 0xd0], None),
    ("add eax,ecx; ret", CALLED, &[0x01, 0xc8, 0xc3], None),
    // cmp ecx,0; je to a function
    ("runs on after je", RUNS_ON, &[0x83, 0xf9, 0, 0x0f, 0x84, 0, 0, 0, 0], Some((5, 0))),
    ("lea r15,[r15+1]; ret", CALLED, &[0x4d, 0x8d, 0x7f, 1, 0xc3], None),
    // or ecx,1; and ecx,7; again: inc eax; loop again
    ("runs on after loop", RUNS_ON, &[0x83, 0xc9, 1, 0x83, 0xe1, 7, 0xff, 0xc0, 0xe2, 0xfc], None),
    ("lea r15,[r15+1]; ret", CALLED, &[0x4d, 0x8d, 0x7f, 1, 0xc3], None),
    (RESUMABLE, RUNS_ON, &[0xe8, 0, 0, 0, 0], Some((1, 0))),
    ("add eax,ecx; ret", CALLED, &[0x01, 0xc8, 0xc3], None),
    // call (function 21, which runs on); lea r15,[r15+1]; ret
    ("call to one that runs on", NO_FLAGS, &[0xe8, 0, 0, 0, 0, 0x4d, 0x8d, 0x7f, 1, 0xc3],
        Some((1, 21))),
    ("stops after inc eax", STOPS, &[0xff, 0xc0], None),
    ("stops after call", STOPS, &[0xe8, 0, 0, 0, 0], Some((1, 0))),
    // 36 saves the return address, rbx and rsp at [rdi+8]; 37 loads them and returns 1 there.
    ("setjmp", CALLED, &[0x48, 0x8b, 0x14, 0x24, 0x48, 0x89, 0x57, 8, 0x48, 0x89, 0x5f, 16, 0x48,
        0x89, 0x67, 24, 0x31, 0xc0, 0xc3], None),
    ("longjmp", CALLED, &[0x48, 0x8b, 0x5f, 16, 0x48, 0x8b, 0x67, 24, 0x48, 0x8b, 0x4f, 8, 0x48,
        0x89, 0x0c, 0x24, 0xb8, 1, 0, 0, 0, 0xc3], None),
    // push rbx; call 36; cmp eax,0; jne out; inc ebx; call 37; mov r15d,0x111 (never runs); out:
    // pop rbx; lea r15,[r15+1]; ret. The compare defines every flag, and they are compared.
    (LONGJMP, ALL, &[0x53, 0xe8, 0, 0, 0, 0, 0x83, 0xf8, 0, 0x75, 13, 0xff, 0xc3,
        0xe8, 0xee, 0xfe, 0xff, 0xff, 0x41, 0xbf, 0x11, 1, 0, 0, 0x5b, 0x4d, 0x8d, 0x7f, 1, 0xc3],
        Some((2, 36))),
];

fn address(index: usize) -> u64 {
    let (_, rule, bytes, _) = FUNCTIONS[index];
    let slot = START + index as u64 * STEP;
    if rule == RUNS_ON {
        slot + STEP - bytes.len() as u64
    } else {
        slot
    }
}

/// Each function's address and its bytes, with the displacement filled in.
fn placed() -> Vec<(u64, Vec<u8>)> {
    let functions = FUNCTIONS.iter().enumerate();
    functions
        .map(|(index, function)| {
            let start = address(index);
            let mut bytes = function.2.to_vec();
            if let Some((at, target)) = function.3 {
                let next = start + at as u64 + 4;
                let distance = address(target as usize).wrapping_sub(next) as u32;
                bytes[at..at + 4].copy_from_slice(&distance.to_le_bytes());
            }
            (start, bytes)
        })
        .collect()
}

/// Two chunks, with neighbouring functions in different ones, and then the C of `lx_return`.
fn emitted() -> Vec<String> {
    let placed = placed();
    let decode = |(start, bytes): &(u64, Vec<u8>)| {
        decode_function("case", bytes, *start, start + bytes.len() as u64).unwrap()
    };
    let even = placed.iter().step_by(2);
    let at = |name| address(FUNCTIONS.iter().position(|f| f.0 == name).unwrap());
    let options = EmitOptions {
        functions_per_chunk: even.len(),
        resume_points: [at(RESUMABLE), at(LONGJMP) + 6].into(),
        exact_flags: true, // the host's flags after calls and returns are compared too
        ..EmitOptions::default()
    };
    let odd = placed.iter().skip(1).step_by(2);
    let functions: Vec<_> = even.chain(odd).map(decode).collect();
    let chunks = emit_chunks(&functions, &options).unwrap();
    let owners = resume_owners(&functions, &options.resume_points);
    assert_eq!(owners, [(at(LONGJMP) + 6, at(LONGJMP))]);
    let (declarations, unwind) = (emit_function_declarations(&functions), emit_unwind(&owners));
    let unwind = format!("#include \"psxrs_cpu.h\"\n{declarations}{unwind}");
    let chunks = chunks.into_iter().map(|chunk| chunk.c);
    chunks.chain([unwind]).collect()
}

#[test]
fn a_return_also_drops_its_immediate() {
    let text = emitted().concat();
    for bytes in ["r4+=8;", "r4+=16;", "r4+=24;", "r4+=32;", "r4+=264;"] {
        assert!(
            text.contains(&format!("t=lx_load(c,r4,8);{bytes}")),
            "{bytes}"
        );
    }
}

/// An end that can continue goes where a jump would, and only such an end is a leaving target.
#[test]
fn an_end_that_can_continue_is_dispatched() {
    for ((start, bytes), (name, rule, ..)) in placed().iter().zip(FUNCTIONS) {
        let end = start + bytes.len() as u64;
        let function = decode_function(*name, bytes, *start, end).unwrap();
        let continues = [RUNS_ON, STOPS].contains(rule);
        assert_eq!(
            leaving_targets(&function).contains(&end) || end_after_call(&function) == Some(end),
            continues,
            "{name}"
        );
        let text = &emit_chunks(&[function], &EmitOptions::default()).unwrap()[0].c;
        let jump = format!("c->rip=0x{end:x}ull;LX_TAIL return lx_dispatch(c);\n}}");
        assert_eq!(text.contains(&jump), continues, "{name}");
    }
}

#[test]
fn calls_and_returns_match_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/call-compare");
    std::fs::create_dir_all(&folder).unwrap();
    let mut table = format!("#define LEAF 0x{START:x}ull\n");
    let mut rows = String::new();
    for ((start, bytes), (name, rule, ..)) in placed().iter().zip(FUNCTIONS) {
        table += &format!("void f_{start:x}(Cpu *c);\n");
        let list: Vec<_> = bytes.iter().map(u8::to_string).collect();
        let (length, list) = (bytes.len(), list.join(","));
        rows += &format!("{{\"{name}\",f_{start:x},0x{start:x}ull,{rule},{length},{{{list}}}}},\n");
    }
    table += &format!("static const Function functions[] = {{\n{rows}}};\n");
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write("psxrs_cpu.h", &runtime_header());
    let [even, odd, unwind] = emitted().try_into().unwrap();
    write("chunk.c", &even);
    write("chunk_odd.c", &odd);
    write("unwind.c", &unwind);
    write("call_cases.h", &table);
    write("host_state.h", include_str!("data/host_state.h"));
    write("harness.c", include_str!("data/call_compare.c"));
    let compile = Command::new(CLANG)
        .current_dir(&folder)
        .args(FLAGS)
        .args(["chunk.c", "chunk_odd.c", "unwind.c", "harness.c"])
        .args(["-o", "call_compare.exe"])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&compile.stderr);
    assert!(compile.status.success(), "{errors}");
    let mut run = Command::new(folder.join("call_compare.exe"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while run.try_wait().unwrap().is_none() {
        if started.elapsed() > LIMIT {
            run.kill().unwrap();
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = run.wait_with_output().unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    println!("{report}");
    let compared = FUNCTIONS
        .iter()
        .filter(|f| [ALL, NO_FLAGS, RUNS_ON, STOPS].contains(&f.1))
        .count();
    assert!(
        output.status.success()
            && report.contains(&format!("compared={compared} wrong=0 reported=2")),
        "{} {report}",
        output.status
    );
}
