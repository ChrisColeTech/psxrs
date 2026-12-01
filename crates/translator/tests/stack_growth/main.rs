#![allow(clippy::unwrap_used)]

//! Lifted functions that jump to each other round a loop use a fixed amount of host stack, however
//! many rounds there are (W-LIFT6). The default run checks the emitted text. `PSXRS_LIFT_PROBE`
//! compiles the loops with the lift's flags, checks that no jump became a call, and runs each loop
//! for 10, 1,000 and 1,000,000 rounds beside the host CPU (`data/stack_growth.c`). Each loop is a
//! process of its own, with a bound on its time and its stack.

mod cases;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

use cases::{CALLED, Case, SAVES, cases, emitted, leaf};
use translator::runtime_header;

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";
const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];
const COMPILE_LIMIT: Duration = Duration::from_secs(120);
const RUN_LIMIT: Duration = Duration::from_secs(30);
/// The most host stack a loop may use, in bytes, for any number of rounds.
const BOUND: usize = 2048;
const TRANSFER: &str = "LX_TAIL return lx_dispatch(c);";

/// Runs `command`, which is stopped at `limit`; its output goes through a file, so that it cannot
/// wait for a reader.
fn bounded(command: &mut Command, log: &Path, limit: Duration) -> (Option<ExitStatus>, String) {
    let file = std::fs::File::create(log).unwrap();
    let command = command.stdout(file.try_clone().unwrap()).stderr(file);
    let mut child = command.spawn().unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if started.elapsed() > limit {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    (status, std::fs::read_to_string(log).unwrap())
}

fn folder(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/stack-growth");
    let folder = root.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("psxrs_cpu.h"), runtime_header()).unwrap();
    folder
}

fn clang(folder: &Path, arguments: &[&str]) {
    let mut command = Command::new(CLANG);
    let command = command.current_dir(folder).args(FLAGS).args(arguments);
    let (status, errors) = bounded(command, &folder.join("clang.txt"), COMPILE_LIMIT);
    let compiled = status.is_some_and(|status| status.success());
    assert!(compiled, "{status:?} {errors}");
}

/// The functions that leave for another one, with how many times each jumps and calls to do it.
/// Guest calls also use the dispatcher, so the transfers are compiled under a name of their own,
/// and `leave` is how they are written. The functions are not inlined: in a copy inside a guest
/// caller, the jump must come back to that caller, so it is a call (`CALLED`).
fn transfers(folder: &Path, chunk: &str, leave: &str) -> Vec<(String, usize, usize)> {
    let text = chunk.replace(TRANSFER, leave);
    let text = text.replace("void f_", "__attribute__((noinline)) void f_");
    let include = "#include \"psxrs_cpu.h\"\n";
    let declared = format!("{include}void lx_transfer(Cpu *c);\n");
    let text = text.replacen(include, &declared, 1);
    std::fs::write(folder.join("transfers.c"), &text).unwrap();
    clang(folder, &["-S", "transfers.c", "-o", "transfers.s"]);
    let assembly = std::fs::read_to_string(folder.join("transfers.s")).unwrap();
    let bodies = text.split("void f_").skip(1);
    bodies
        .filter(|body| body.contains("lx_transfer(c)"))
        .map(|body| {
            let name = format!("f_{}", body.split('(').next().unwrap());
            let lines = assembly
                .lines()
                .skip_while(|line| !line.starts_with(&format!("{name}:")))
                .take_while(|line| !line.contains(".seh_endproc"))
                .filter(|line| line.contains("lx_transfer"));
            let (calls, jumps): (Vec<_>, Vec<_>) = lines.partition(|line| line.contains("call"));
            (name, jumps.len(), calls.len())
        })
        .collect()
}

#[test]
fn every_transfer_is_emitted_as_a_tail_call() {
    let text: String = emitted(&cases()).into_iter().map(|chunk| chunk.c).collect();
    // What is left is guest calls, which return here: the `call rdx` of one kind.
    let rest = text.replace(TRANSFER, "");
    let calls = rest.matches("lx_dispatch(c);if(c->halted)return;").count();
    let calling = cases().iter().filter(|case| case.calls()).count();
    assert_eq!(calls, calling);
    assert_eq!(rest.matches("lx_dispatch(c)").count(), calling);
    assert!(text.matches(TRANSFER).count() >= 2 * cases().len());
    let header = runtime_header();
    assert!(header.contains("#define LX_TAIL __attribute__((musttail))"));
}

#[test]
fn no_transfer_compiles_to_a_call() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let folder = folder("code");
    let mut functions = 0;
    for chunk in emitted(&cases()) {
        for (name, jumps, calls) in transfers(&folder, &chunk.c, "LX_TAIL return lx_transfer(c);") {
            assert!(
                jumps > 0 && calls == 0,
                "{name}: {jumps} jumps, {calls} calls"
            );
            functions += 1;
        }
    }
    // Every function but the callers of `CALLED`, which only call and return.
    let cases = cases();
    let all: usize = cases.iter().map(|case| case.functions.len()).sum();
    let callers = cases.iter().filter(|case| case.kind == CALLED).count();
    assert_eq!(functions, all - callers);
    // The check can fail: as these were written before, the optimiser kept some as calls.
    let old = transfers(&folder, &emitted(&cases)[0].c, "lx_transfer(c);return;");
    let called = old.iter().filter(|function| function.2 > 0).count();
    println!(
        "functions={functions}; written as before, {called} of {} call",
        old.len()
    );
    assert!(called > 0);
}

/// The harness's tables: every function's code, and every case.
fn tables(cases: &[Case]) -> String {
    let leaf = leaf(cases);
    let mut table = format!("#define LEAF 0x{leaf:x}ull\nenum {{ BOUND = {BOUND} }};\n");
    let mut rows = String::new();
    let ret = (leaf, vec![0xc3]);
    for (start, bytes) in cases.iter().flat_map(|case| &case.functions).chain([&ret]) {
        let list: Vec<_> = bytes.iter().map(u8::to_string).collect();
        let (length, list) = (bytes.len(), list.join(","));
        writeln!(table, "void f_{start:x}(Cpu *c);").unwrap();
        writeln!(rows, "{{0x{start:x}ull,f_{start:x},{length},{{{list}}}}},").unwrap();
    }
    write!(table, "static const Code codes[] = {{\n{rows}}};\n").unwrap();
    table += "static const Case cases[] = {\n";
    for case in cases {
        let Case {
            name, entry, a, b, ..
        } = case;
        writeln!(
            table,
            "{{\"{name}\",0x{entry:x}ull,0x{a:x}ull,0x{b:x}ull}},"
        )
        .unwrap();
    }
    table + "};\n"
}

#[test]
fn a_loop_of_jumps_uses_a_fixed_amount_of_host_stack() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let folder = folder("run");
    let cases = cases();
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    let chunks = emitted(&cases);
    for chunk in &chunks {
        write(&format!("chunk_{}.c", chunk.number), &chunk.c);
    }
    write("stack_cases.h", &tables(&cases));
    write("host_state.h", include_str!("../data/host_state.h"));
    write("harness.c", include_str!("../data/stack_growth.c"));
    // One of the bodies saves a vector register, which the jump must restore first. Its resumable
    // form keeps nothing in one, so clang has none to save.
    clang(&folder, &["-S", "chunk_0.c", "-o", "chunk_0.s"]);
    let assembly = std::fs::read_to_string(folder.join("chunk_0.s")).unwrap();
    let saving = cases.iter().filter(|case| case.body == SAVES);
    for case in saving.filter(|case| !case.name.starts_with("resumable")) {
        let body = assembly.split(&format!("\nf_{:x}:", case.a)).nth(1);
        let body = body.unwrap().split(".seh_endproc").next().unwrap();
        assert!(body.contains(".seh_savexmm"), "{}", case.name);
    }
    // Some callers hold a copy of their loop's first function, or that kind would prove nothing.
    let copied = cases.iter().filter(|case| case.kind == CALLED);
    let copied = copied.filter(|case| {
        let caller = assembly.split(&format!("\nf_{:x}:", case.entry)).nth(1);
        let caller = caller.unwrap().split(".seh_endproc").next().unwrap();
        caller.contains("callq\tlx_dispatch")
    });
    let copied = copied.count();
    println!("callers with a copy of their callee: {copied}");
    assert!(copied > 0);
    let sources = ["chunk_0.c", "chunk_1.c", "harness.c"];
    assert_eq!(chunks.len() + 1, sources.len());
    clang(&folder, &[&sources[..], &["-o", "stack.exe"]].concat());
    let mut failed = String::new();
    for (index, case) in cases.iter().enumerate() {
        let mut run = Command::new(folder.join("stack.exe"));
        let run = run.arg(index.to_string());
        let started = Instant::now();
        let (status, report) = bounded(run, &folder.join("run.txt"), RUN_LIMIT);
        let seconds = started.elapsed().as_secs_f32();
        let report = report.replace("\r\n", "; ");
        println!("{}: {report}{seconds:.2} s", case.name);
        let used: Vec<_> = report.split("stack=").skip(1).collect();
        let used: Vec<_> = used.iter().map(|used| used.split(' ').next()).collect();
        let fixed = used.len() == 6 && used.iter().all(|bytes| *bytes == used[0]);
        if !fixed || !status.is_some_and(|status| status.success()) {
            writeln!(failed, "{}: {status:?} {report}", case.name).unwrap();
        }
    }
    assert!(failed.is_empty(), "{failed}");
}
