#![allow(clippy::unwrap_used)]

//! x86's memory order between guest threads (W-LIFT4). Guest threads are host threads, so the C
//! compiler must keep every guest access, in program order. Each case is a short lifted function
//! that breaks if it does not (`data/memory_order.c`). The default run checks the emitted text;
//! `PSXRS_LIFT_PROBE` compiles the cases with the lift's flags, checks their machine code, and
//! runs them against a second thread, with a time bound on each case and on the whole run.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use translator::{EmitOptions, decode_function, emit_chunks, runtime_header};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];
const LIMIT: Duration = Duration::from_secs(60);

/// What the machine code must show: a loop that still reads guest memory, or this many accesses.
enum Code {
    Loop,
    Accesses(usize),
    Unchecked,
}

/// Name, bytes, what the harness does, whether the flag is on the stack, and the machine code.
/// The flag is at `[rdi]`, the data at `[rdi+0x40]`. `CALLED` follows the cases.
#[rustfmt::skip]
const CASES: &[(&str, &[u8], &str, u8, Code)] = &[
    // L: cmp dword [rdi],0; je L
    ("plain", &[0x83, 0x3f, 0, 0x74, 0xfb, 0xc3], "SPIN", 0, Code::Loop),
    // L: pause; cmp dword [rdi],0; je L
    ("pause", &[0xf3, 0x90, 0x83, 0x3f, 0, 0x74, 0xf9, 0xc3], "SPIN", 0, Code::Loop),
    // L: call CALLED; test eax,eax; je L. The call's target is filled in by `emitted`.
    ("called", &[0xe8, 0, 0, 0, 0, 0x85, 0xc0, 0x74, 0xf7, 0xc3], "SPIN", 0, Code::Unchecked),
    // L: cmp qword [rsp+8],0; je L
    ("stack", &[0x48, 0x83, 0x7c, 0x24, 8, 0, 0x74, 0xf8, 0xc3], "SPIN", 1, Code::Loop),
    // L: movdqa xmm0,[rdi]; movq rax,xmm0; test rax,rax; je L
    ("vector", &[0x66, 0x0f, 0x6f, 0x07, 0x66, 0x48, 0x0f, 0x7e, 0xc0, 0x48, 0x85, 0xc0, 0x74,
        0xf2, 0xc3], "SPIN", 0, Code::Loop),
    // L: fild dword [rdi]; fistp dword [rsi]; cmp dword [rsi],0; je L
    ("x87", &[0xdb, 0x07, 0xdb, 0x1e, 0x83, 0x3e, 0, 0x74, 0xf7, 0xc3], "SPIN", 0, Code::Loop),
    // L: mov rdi,rdx; scasd; je L
    ("string", &[0x48, 0x89, 0xd7, 0xaf, 0x74, 0xfa, 0xc3], "SPIN", 0, Code::Loop),
    // mov dword [rdi],1; L: cmp dword [rdi+0x40],0; je L; mov dword [rdi],2
    ("handshake", &[0xc7, 0x07, 1, 0, 0, 0, 0x83, 0x7f, 0x40, 0, 0x74, 0xfa, 0xc7, 0x07, 2, 0, 0,
        0, 0xc3], "HANDSHAKE", 0, Code::Loop),
    // mov [rdi+0x40],eax; mov [rdi],ecx; mov [rdi+0x40],edx
    ("publish", &[0x89, 0x47, 0x40, 0x89, 0x0f, 0x89, 0x57, 0x40, 0xc3], "PUBLISH", 0,
        Code::Accesses(3)),
    // mov eax,[rdi+0x40]; mov ecx,[rdi]; mov edx,[rdi+0x40]
    ("observe", &[0x8b, 0x47, 0x40, 0x8b, 0x0f, 0x8b, 0x57, 0x40, 0xc3], "OBSERVE", 0,
        Code::Accesses(3)),
    // The same waits for the flag to become zero. A bad address reads as zero, so it leaves the
    // loop, and nothing but the access itself then keeps the load in it.
    ("clear", &[0x83, 0x3f, 0, 0x75, 0xfb, 0xc3], "CLEAR", 0, Code::Loop),
    ("clear+pause", &[0xf3, 0x90, 0x83, 0x3f, 0, 0x75, 0xf9, 0xc3], "CLEAR", 0, Code::Loop),
    ("clear+call", &[0xe8, 0, 0, 0, 0, 0x85, 0xc0, 0x75, 0xf7, 0xc3], "CLEAR", 0, Code::Unchecked),
    ("clear+stack", &[0x48, 0x83, 0x7c, 0x24, 8, 0, 0x75, 0xf8, 0xc3], "CLEAR", 1, Code::Loop),
    ("clear+vector", &[0x66, 0x0f, 0x6f, 0x07, 0x66, 0x48, 0x0f, 0x7e, 0xc0, 0x48, 0x85, 0xc0,
        0x75, 0xf2, 0xc3], "CLEAR", 0, Code::Loop),
    ("clear+string", &[0x48, 0x89, 0xd7, 0xaf, 0x75, 0xfa, 0xc3], "CLEAR", 0, Code::Loop),
    // mov eax,[rdi+0x40]; test eax,eax; je R; mov ecx,[rdi]; test ecx,ecx; je R;
    // mov edx,[rdi+0x40]; R: ret
    ("reread", &[0x8b, 0x47, 0x40, 0x85, 0xc0, 0x74, 9, 0x8b, 0x0f, 0x85, 0xc9, 0x74, 3, 0x8b,
        0x57, 0x40, 0xc3], "OBSERVE", 0, Code::Accesses(4)),
    // vpmaskmovd [rdi],ymm1,ymm0
    ("masked", &[0xc4, 0xe2, 0x75, 0x8e, 0x07, 0xc3], "MASKED", 0, Code::Unchecked),
];
/// mov eax,[rdi]
const CALLED: &[u8] = &[0x8b, 0x07, 0xc3];

fn emitted() -> String {
    let called = 0x1000 + 0x100 * CASES.len() as u64;
    let mut functions = vec![decode_function("g", CALLED, called, called + 3).unwrap()];
    for (start, case) in (0x1000..).step_by(0x100).zip(CASES) {
        let mut bytes = case.1.to_vec();
        if bytes[0] == 0xe8 {
            bytes[1..5].copy_from_slice(&((called - start - 5) as u32).to_le_bytes());
        }
        let end = start + bytes.len() as u64;
        functions.push(decode_function(case.0, &bytes, start, end).unwrap());
    }
    let chunks = emit_chunks(&functions, &EmitOptions::default()).unwrap();
    chunks.into_iter().map(|chunk| chunk.c).collect()
}

#[test]
fn pause_emits_the_hosts_pause() {
    assert_eq!(emitted().matches("lx_pause();").count(), 2);
}

/// The instructions of one function, as clang's assembly text.
fn body<'a>(assembly: &'a str, name: &str) -> Vec<&'a str> {
    assembly
        .lines()
        .skip_while(|line| !line.starts_with(&format!("{name}:")))
        .take_while(|line| !line.contains(".seh_endproc"))
        .map(str::trim)
        .filter(|line| line.starts_with(".L") || !line.starts_with(['.', '#']))
        .collect()
}

/// A guest access adds the guest address to `memory_base`, so it has a base and an index register
/// and one of the cases' small offsets. The `Cpu`'s fields have one register, or a larger offset.
fn is_guest(line: &str) -> bool {
    !line.starts_with("lea")
        && line.split_once('(').is_some_and(|(before, after)| {
            let offset = before.rsplit([' ', '\t', ',']).next().unwrap_or("");
            let operand = after.split(')').next().unwrap_or("");
            operand.contains(',') && matches!(offset, "" | "8" | "64")
        })
}

fn check(name: &str, code: &Code, body: &[&str]) -> Result<(), String> {
    let show = || format!("{name}:\n{}", body.join("\n"));
    match code {
        Code::Unchecked => Ok(()),
        Code::Accesses(count) => {
            let found = body.iter().filter(|line| is_guest(line)).count();
            (found >= *count).then_some(()).ok_or_else(show)
        }
        Code::Loop => {
            let reads = body.iter().enumerate().any(|(end, line)| {
                let target = line.split_whitespace().last().unwrap_or("");
                line.starts_with('j')
                    && body[..end]
                        .iter()
                        .position(|label| label.split(':').next() == Some(target))
                        .is_some_and(|start| body[start..end].iter().any(|line| is_guest(line)))
            });
            reads.then_some(()).ok_or_else(show)
        }
    }
}

#[test]
fn guest_threads_see_x86_order() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/memory-order");
    std::fs::create_dir_all(&output).unwrap();
    let mut table = String::from("static const Case cases[] = {\n");
    for (start, (name, _, kind, stack, _)) in (0x1000..).step_by(0x100).zip(CASES) {
        table = format!("void f_{start:x}(Cpu *c);\n{table}");
        table += &format!("{{\"{name}\",f_{start:x},{kind},{stack}}},\n");
    }
    let write = |name: &str, text: &str| std::fs::write(output.join(name), text).unwrap();
    write("psxrs_cpu.h", &runtime_header());
    write("chunk.c", &emitted());
    write("memory_cases.h", &format!("{table}}};\n"));
    write("harness.c", include_str!("data/memory_order.c"));
    let commands: [&[&str]; 2] = [
        &["-S", "chunk.c", "-o", "chunk.s"],
        &["chunk.c", "harness.c", "-o", "memory_order.exe"],
    ];
    for arguments in commands {
        let mut compile = Command::new(CLANG);
        let compile = compile.current_dir(&output).args(FLAGS).args(arguments);
        let result = compile.output().unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{errors}");
    }
    let assembly = std::fs::read_to_string(output.join("chunk.s")).unwrap();
    let mut faults = Vec::new();
    if !assembly.contains("\tpause") {
        faults.push("pause has no instruction".to_owned());
    }
    for (start, case) in (0x1000..).step_by(0x100).zip(CASES) {
        let name = format!("f_{start:x}");
        faults.extend(check(case.0, &case.4, &body(&assembly, &name)).err());
    }
    let mut run = Command::new(output.join("memory_order.exe"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while run.try_wait().unwrap().is_none() {
        if started.elapsed() > LIMIT {
            run.kill().unwrap();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let report = run.wait_with_output().unwrap();
    let report = String::from_utf8_lossy(&report.stdout);
    println!("{report}machine code faults={}", faults.len());
    let summary = format!("cases={} wrong=0 stuck=0", CASES.len());
    assert!(
        report.contains(&summary) && faults.is_empty(),
        "{report}{}",
        faults.join("\n\n")
    );
}
