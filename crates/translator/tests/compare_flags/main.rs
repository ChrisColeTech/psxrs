#![allow(clippy::unwrap_used)]

//! Float compares whose flags are read by the code around them, against the host CPU.
//!
//! A compare's helper used to take ZF, PF and CF out of one assembly block as three flag outputs.
//! Alone it was right. In whole functions, clang 23.1.5 put `xor`, `shl` and `add` between the
//! compare and its read of CF, which then was that instruction's carry. So these tests compile
//! whole synthetic functions (`shapes.rs`), and the helper's old form must fail here.
//!
//! The default run checks the emitted text. `PSXRS_LIFT_PROBE` compiles the
//! functions with the lift's flags, reads the object code, and runs them on the host CPU and as
//! lifted C (`data/compare_flags.c`).

mod shapes;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use shapes::{COUNT, START, decoded, shapes};
use translator::{EmitOptions, emit_chunks, runtime_header};

const TOOLS: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin";
const FLAGS: [&str; 3] = ["-O2", "-fno-vectorize", "-fno-slp-vectorize"];
const LIMIT: Duration = Duration::from_secs(60);
const HELPER: &str = "lx_fp_compare_flags(Cpu*c,";
/// The old helper: the type of its three flags, and its assembly.
const OLD_TYPE: &str = "int zf,pf,cf;";
const OLD: &str = r#"#define LX_COMIS(OP) __asm__ volatile(OP " %4,%3":"=@ccz"(zf),"=@ccp"(pf),"=@ccc"(cf):"x"(v),"x"(w))"#;
/// Instructions between a compare and a read of its flags that would change them.
const WRITES: [&str; 18] = [
    "xor", "add", "sub", "and", "or", "shl", "shr", "sar", "inc", "dec", "neg", "test", "cmp",
    "imul", "adc", "sbb", "bt", "rol",
];

/// The header with the old helper in place of the present one.
fn old_header() -> String {
    let header = runtime_header();
    let (before, after) = header.split_once(HELPER).unwrap();
    let replace = |text: &str, start: &str, end: &str, with: &str| {
        let from = text.find(start).unwrap();
        let to = from + text[from..].find(end).unwrap();
        format!("{}{with}{}", &text[..from], &text[to..])
    };
    let after = replace(after, "uint8_t zf,pf,cf;", "lx_vec_get", OLD_TYPE);
    let after = replace(&after, "#define LX_COMIS(OP)", "\n  if(ew==4", OLD);
    format!("{before}{HELPER}{after}")
}

/// What the object code does after each compare.
#[derive(Debug, Default, PartialEq)]
struct Reads {
    compares: usize,
    /// `sete`, `setp` and `setb` come straight after the compare.
    together: usize,
    /// `sete` and `setp` come straight after the compare, and an instruction that changes the
    /// flags comes before the `setb`. Anything that could give the `setb` to other code ends the
    /// search uncounted: a jump, a call, a return, another compare or another carry reader.
    changed: usize,
}

/// Whether the search for a compare's `setb` ends at this instruction.
fn ends(name: &str) -> bool {
    ["j", "call", "ret", "cmov", "set", "adc", "sbb"]
        .iter()
        .any(|start| name.starts_with(start))
        || name.contains("comis")
}

fn reads(disassembly: &str) -> Reads {
    let mut found = Reads::default();
    let mnemonic = |line: &str| {
        let (address, rest) = line.split_once(':')?;
        u64::from_str_radix(address.trim(), 16).ok()?;
        rest.split_whitespace().next().map(str::to_owned)
    };
    let code: Vec<String> = disassembly.lines().filter_map(mnemonic).collect();
    for (at, name) in code.iter().enumerate() {
        if !name
            .trim_start_matches('v')
            .trim_start_matches('u')
            .starts_with("comis")
        {
            continue;
        }
        let after = &code[at + 1..];
        found.compares += 1;
        found.together +=
            usize::from(after.starts_with(&["sete", "setp", "setb"].map(String::from)));
        let changes = |it: &String| {
            let base = it.trim_end_matches(['b', 'w', 'l', 'q']);
            WRITES.contains(&it.as_str()) || WRITES.contains(&base)
        };
        if let Some(rest) = after.strip_prefix(&["sete", "setp"].map(String::from)) {
            let until = rest.iter().position(|it| ends(it));
            let own = until.filter(|&at| rest[at] == "setb");
            found.changed += usize::from(own.is_some_and(|at| rest[..at].iter().any(changes)));
        }
    }
    found
}

#[test]
fn only_a_compares_own_setb_counts_as_changed() {
    let changed = |names: &str| {
        let line = |(at, name): (usize, &str)| format!("{at:x}: {name}\n");
        let text: String = names.split(' ').enumerate().map(line).collect();
        reads(&text).changed
    };
    assert_eq!(changed("ucomisd sete setp setb"), 0);
    assert_eq!(changed("ucomisd sete setp movq xorl setb"), 1);
    for other in ["jmp", "callq", "retq", "comiss", "cmovaeq", "setae", "sbbq"] {
        let names = format!("ucomisd sete setp xorl {other} addq setb");
        assert_eq!(changed(&names), 0, "{names}");
    }
    assert_eq!(changed("ucomisd movq addq setb"), 0);
}

/// The functions compiled with `header`: their object code's reads, and the harness's report.
fn compiled(name: &str, header: &str) -> (Reads, String) {
    let folder = folder(name);
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    let made = shapes();
    let functions = decoded(&made);
    let chunks = emit_chunks(&functions, &EmitOptions::default()).unwrap();
    let text: String = chunks.into_iter().map(|chunk| chunk.c).collect();
    let mut image = Vec::new();
    let (mut table, mut declared) = (String::new(), String::new());
    for shape in &made {
        image.resize((shape.start - START) as usize, 0xcc);
        image.extend(&shape.code);
        let start = shape.start;
        writeln!(declared, "void f_{start:x}(Cpu *c);").unwrap();
        writeln!(table, "{{\"{}\",f_{start:x},0x{start:x}}},", shape.name).unwrap();
    }
    let list: Vec<String> = image.iter().map(u8::to_string).collect();
    let cases = format!(
        "#define IMAGE_START 0x{START:x}ull\nstatic const uint8_t image[] = {{{}}};\n{declared}\
         static const Case cases[] = {{\n{table}}};\n",
        list.join(",")
    );
    write("psxrs_cpu.h", header);
    write("chunk.c", &text);
    write("cases.h", &cases);
    write("harness.c", include_str!("../data/compare_flags.c"));
    let tool = |tool: &str, arguments: &[&str]| {
        let command = Path::new(TOOLS).join(tool);
        let output = Command::new(command)
            .current_dir(&folder)
            .args(arguments)
            .output();
        let output = output.unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{tool}: {errors}");
        String::from_utf8(output.stdout).unwrap()
    };
    tool("clang.exe", &[&FLAGS[..], &["-c", "chunk.c"]].concat());
    let disassembly = tool("llvm-objdump.exe", &["-d", "--no-show-raw-insn", "chunk.o"]);
    let link = ["harness.c", "chunk.o", "-o", "compare_flags.exe"];
    tool("clang.exe", &[&FLAGS[..], &link].concat());
    let report = run(&folder.join("compare_flags.exe"));
    println!("{name}: {:?}\n{report}", reads(&disassembly));
    (reads(&disassembly), report)
}

fn folder(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/compare-flags");
    let folder = root.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs the harness, which is ended if it takes too long.
fn run(harness: &Path) -> String {
    let mut child = Command::new(harness)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > LIMIT {
            child.kill().unwrap();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{} {report}", output.status);
    report
}

/// The compiler may put other instructions between an assembly block and its flag outputs
/// (`=@cc...`), and they can change the flags. So a block stores each flag itself.
#[test]
fn no_header_assembly_has_a_flag_output() {
    let header = runtime_header();
    let found: Vec<_> = header
        .lines()
        .filter(|line| line.contains("=@cc"))
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_synthetic_function_is_lifted_whole() {
    let functions = decoded(&shapes());
    assert_eq!(functions.len(), COUNT + 1);
    let chunks = emit_chunks(&functions, &EmitOptions::default()).unwrap();
    let text: String = chunks.into_iter().map(|chunk| chunk.c).collect();
    assert!(
        !text.contains("lx_unsupported("),
        "an instruction is not lifted"
    );
    assert!(text.matches("lx_fp_compare_flags(").count() > 4 * COUNT);
}

#[test]
fn the_flags_after_a_compare_match_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (reads, report) = compiled("present", &runtime_header());
    assert!(reads.compares > 4 * COUNT, "{reads:?}");
    assert_eq!((reads.together, reads.changed), (reads.compares, 0));
    let right = format!("cases={} wrong=0", COUNT + 1);
    assert!(report.contains(&right), "{report}");
}

/// Whether these functions can still find the fault. That depends on the compiler, so a failure
/// is about the tests and not about the product.
#[test]
fn the_old_helper_fails_on_these_functions() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let (reads, report) = compiled("old", &old_header());
    let wrong = report.matches("WRONG ").count();
    assert!(
        reads.changed > 3 && wrong > 3,
        "this compiler builds the old helper well enough here, so these functions may no longer \
         find its fault. The product is not at fault: the functions need other shapes. \
         {reads:?}, {wrong} wrong"
    );
}
