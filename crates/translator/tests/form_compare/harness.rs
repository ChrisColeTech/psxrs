//! Writes the cases as C, compiles them as a build does, and runs the harness.

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use iced_x86::{OpKind, Register, RflagsBits};
use translator::{DecodedFunction, EmitOptions, decode_function, emit_chunks, runtime_header};

use crate::cases::{Case, Rule};

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
/// The flags a build uses (`build/src/lift/toolchain.rs`).
const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];
const JOBS: usize = 8;

fn undefined_flags(case: &Case) -> u32 {
    let undefined = case.instruction.rflags_undefined();
    let bits = [
        (RflagsBits::OF, 0x800),
        (RflagsBits::SF, 0x80),
        (RflagsBits::ZF, 0x40),
        (RflagsBits::AF, 0x10),
        (RflagsBits::CF, 1),
        (RflagsBits::PF, 4),
    ];
    let set = bits.iter().filter(|(bit, _)| undefined & bit != 0);
    set.map(|(_, flag)| flag).sum()
}

/// The case's row of `cases.h`, in the order of the harness's `Case`.
fn row(case: &Case) -> String {
    let i = &case.instruction;
    let name = format!("{:?}", i.mnemonic()).to_lowercase();
    let memory = (0..i.op_count()).any(|n| i.op_kind(n) == OpKind::Memory);
    let size = if memory { i.memory_size().size() } else { 0 };
    let width = match i.op_kind(0) {
        OpKind::Register => i.op0_register().size() * 8,
        _ => i.memory_size().size() * 8,
    };
    let shift = match name.as_str() {
        "shl" | "sal" | "shr" => 's',
        "sar" => 'a',
        "shld" | "shrd" => 'd',
        _ => 'r',
    };
    let last = i.op_count().saturating_sub(1);
    let count = match i.op_kind(last) {
        OpKind::Immediate8 if case.rule == Rule::Shift => i32::from(i.immediate8()),
        _ => -1,
    };
    let index = match case.rule {
        Rule::BitString => i.op1_register().full_register() as u32 - Register::RAX as u32,
        _ => 0,
    };
    let (skip, bytes) = match case.rule {
        Rule::Approximate => {
            let register = i.op0_register();
            let scalar = name.ends_with("ss");
            let bytes = if scalar { 4 } else { register.size() };
            (register.number() as i32, bytes)
        }
        _ => (-1, 0),
    };
    let list: Vec<_> = case.bytes.iter().map(u8::to_string).collect();
    format!(
        "{{{},\"{}\",f_{:x},0x{:x},{},{},{size},{width},'{shift}',{count},{index},{skip},{bytes},{},{},{{{}}}}},\n",
        case.form,
        case.name,
        case.address,
        case.address,
        case.rule as u32,
        case.base,
        undefined_flags(case),
        case.bytes.len(),
        list.join(",")
    )
}

fn decoded(case: &Case) -> DecodedFunction {
    let end = case.address + case.bytes.len() as u64;
    decode_function("case", &case.bytes, case.address, end).unwrap()
}

fn clang(folder: &Path, arguments: &[&str]) {
    let mut command = Command::new(CLANG);
    command.current_dir(folder).args(FLAGS).args(arguments);
    let run = command.output().unwrap();
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{errors}");
}

/// Emits, compiles and runs the cases, which are `stride` bytes apart; returns the report.
pub fn run(folder: &Path, cases: &[Case], stride: u64) -> String {
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder).unwrap();
    let functions: Vec<_> = cases.iter().map(decoded).collect();
    let options = EmitOptions {
        functions_per_chunk: 250,
        declarations_per_chunk: false,
        ..EmitOptions::default()
    };
    let chunks = emit_chunks(&functions, &options).unwrap();
    let mut table = String::new();
    for case in cases {
        writeln!(table, "void f_{:x}(Cpu *c);", case.address).unwrap();
    }
    table += "static const Case cases[] = {\n";
    table.extend(cases.iter().map(row));
    table += "};\n";
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    let round = include_str!("../data/form_compare_round.h");
    write("cases.h", &table);
    write("stride.h", &format!("enum {{ STRIDE = {stride} }};\n"));
    write("host_state.h", include_str!("../data/host_state.h"));
    write("psxrs_cpu.h", &runtime_header());
    write("form_compare_round.h", round);
    write("harness.c", include_str!("../data/form_compare.c"));
    for chunk in &chunks {
        write(&format!("chunk{}.c", chunk.number), &chunk.c);
    }
    let next = AtomicUsize::new(0);
    let compile = || {
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            if n >= chunks.len() {
                break;
            }
            let (source, object) = (format!("chunk{n}.c"), format!("chunk{n}.o"));
            clang(folder, &["-c", &source, "-o", &object]);
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..JOBS {
            scope.spawn(compile);
        }
    });
    let objects: Vec<_> = (0..chunks.len()).map(|n| format!("chunk{n}.o")).collect();
    write("objects.rsp", &objects.join("\n"));
    let link = ["harness.c", "@objects.rsp", "-o", "form_compare.exe"];
    clang(folder, &link);
    let rounds = std::env::var("PSXRS_FORM_ROUNDS").unwrap_or("1000".into());
    let mut command = Command::new(folder.join("form_compare.exe"));
    let output = command.arg(rounds).output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    write("report.txt", &text);
    let done = text.lines().filter(|line| line.starts_with("R\t")).count();
    let complete = output.status.success() && done == cases.len();
    assert!(complete, "stopped after case {done}");
    text
}
