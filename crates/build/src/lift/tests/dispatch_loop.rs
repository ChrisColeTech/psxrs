//! Opt-in (`PSXRS_LIFT_PROBE`: it runs llvm-mingw's clang and llvm-dlltool): a guest loop through
//! the real runner's dispatchers uses a fixed amount of host stack (W-LIFT6), as one image and as
//! two DLLs and an executable. Every round goes from `A` to an import stub, so through
//! `lx_dispatch`, its trace hook and `lx_dynamic_dispatch`, then to `B`, and back to `A`. The
//! trace hook also measures the stack, and stops the run when it passes `BOUND`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use translator::{DecodedFunction, EmitOptions, decode_function, emit_chunks};

use super::Part;
use crate::constants::compile::DISPATCH_TABLE;
use crate::lift::{runner, toolchain};

const ENTRY: u64 = 0x40_0000;
const A: u64 = 0x40_1000;
const B: u64 = 0x40_2000;
/// `jmp [rip+0xfa]` is here, and the slot it reads, which holds `B`, is at 0x1100.
const STUB: u64 = 0x1000;
/// The stack the loop may use, in bytes, for any number of rounds.
const BOUND: u64 = 4096;
const LIMIT: Duration = Duration::from_secs(60);

const MEASURE: &str = "static uintptr_t top,low;static uint64_t dispatches;\n\
static __attribute__((noinline)) void measure(void){dispatches++;\
uintptr_t here=(uintptr_t)__builtin_frame_address(0);if(!top)top=low=here;if(here<low)low=here;\
if(top-low>LX_BOUND){printf(\"GREW\\n\");fflush(stdout);_exit(3);}}\n\
void lx_trace_dispatch(Cpu*c){measure();";

fn jump(opcode: &[u8], at: u64, target: u64) -> Vec<u8> {
    let next = at + opcode.len() as u64 + 4;
    [opcode, &(target.wrapping_sub(next) as u32).to_le_bytes()].concat()
}

fn functions() -> Vec<DecodedFunction> {
    // mov ecx,[0x1200]; jmp A
    let mut entry = vec![0x8b, 0x0c, 0x25, 0, 0x12, 0, 0];
    entry.extend(jump(&[0xe9], ENTRY + 7, A));
    // addps xmm0,xmm1; roundps xmm2,xmm0,3; dec ecx; jne the stub; ret
    let mut body = vec![
        0x0f, 0x58, 0xc1, 0x66, 0x0f, 0x3a, 0x08, 0xd0, 3, 0xff, 0xc9,
    ];
    body.extend(jump(&[0x0f, 0x85], A + body.len() as u64, STUB));
    body.push(0xc3);
    // addps xmm1,xmm0; jmp A
    let mut back = vec![0x0f, 0x58, 0xc8];
    back.extend(jump(&[0xe9], B + 3, A));
    [(ENTRY, entry), (A, body), (B, back)]
        .into_iter()
        .map(|(start, bytes)| {
            decode_function("loop", &bytes, start, start + bytes.len() as u64).unwrap()
        })
        .collect()
}

fn manifest() -> relinker::NativeManifest {
    let json = serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS4", "title": "t", "title_id": "TEST00004",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": ENTRY,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    serde_json::from_value(json).unwrap()
}

/// The real runner, with the measurement and the guest's one page of data.
fn runner_source() -> String {
    let source = runner::source(&manifest(), ENTRY).unwrap();
    let data = format!(
        "if(!commit_guest({STUB:#x},0x1000,PAGE_READWRITE))return 3;\
         memcpy(guest_base+{STUB:#x},\"\\xff\\x25\\xfa\\0\\0\\0\",6);\
         *(uint64_t*)(guest_base+0x1100)={B:#x};\
         *(uint32_t*)(guest_base+0x1200)=(uint32_t)atoi(getenv(\"ROUNDS\"));"
    );
    let report = "output(\"DISPATCHES %llu\\nSTACK %llu\\n\",(unsigned long long)dispatches,\
                  (unsigned long long)(top-low));output(\"DONE";
    let measure = MEASURE.replace("LX_BOUND", &BOUND.to_string());
    let changes = [
        ("void lx_trace_dispatch(Cpu*c){", measure.as_str()),
        runner::EVERY_DISPATCH,
        ("if(load_modules())return 3;", &data),
        ("output(\"DONE", report),
    ];
    changes.iter().fold(source, |text, (from, to)| {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text.replace(from, to)
    })
}

/// Compiles one generated source as the build does; also as assembly, which it returns.
fn compile(clang: &Path, root: &Path, name: &str, text: &str) -> (PathBuf, String) {
    let source = root.join("generated").join(name);
    std::fs::write(&source, text).unwrap();
    let object = root.join("objects").join(format!("{name}.o"));
    let assembly = object.with_extension("s");
    for (kind, output) in [("-c", &object), ("-S", &assembly)] {
        let result = Command::new(clang)
            .current_dir(root)
            .args(toolchain::flags(&source))
            .args(["-I.", kind, "-o"])
            .args([output, &source])
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{errors}");
    }
    (object, std::fs::read_to_string(&assembly).unwrap())
}

/// The host stack the loop used, or `None` when it passed the bound, failed or took too long.
fn stack(image: &Path, rounds: u32) -> Option<u64> {
    let log = image.with_file_name("run.txt");
    let mut child = Command::new(image)
        .current_dir(image.parent().unwrap())
        .env("ROUNDS", rounds.to_string())
        .env("PSXRS_X5_CONTINUE", "1")
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if started.elapsed() > LIMIT {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let text = std::fs::read_to_string(&log).unwrap();
    println!("{rounds} rounds: {status:?} {}", text.replace("\r\n", "; "));
    status.filter(|status| status.success())?;
    assert!(text.contains("DONE 0 "), "{text}");
    // The entry and the first A, then the stub, B and A for each later round. The stack is
    // measured at every one of them.
    let expected = format!("DISPATCHES {}", 2 + 3 * (u64::from(rounds) - 1));
    assert!(text.lines().any(|line| line.trim() == expected), "{text}");
    let used = text.split("STACK ").nth(1)?.lines().next()?;
    used.trim().parse().ok()
}

#[test]
fn a_loop_through_the_real_dispatchers_uses_a_fixed_amount_of_host_stack() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let clang = toolchain::clang().unwrap();
    let root = std::env::temp_dir().join(format!("psxrs-dispatch-loop-{}", std::process::id()));
    for folder in ["generated", "objects"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let functions = functions();
    std::fs::write(root.join("psxrs_cpu.h"), translator::runtime_header()).unwrap();
    std::fs::write(root.join("runner.c"), runner_source()).unwrap();
    let options = EmitOptions {
        functions_per_chunk: 2,
        ..EmitOptions::default()
    };
    let chunks = emit_chunks(&functions, &options).unwrap();
    let mut parts = Vec::new();
    for chunk in &chunks {
        let name = format!("chunk_{}.c", chunk.number);
        let (object, assembly) = compile(&clang, &root, &name, &chunk.c);
        // No guest calls here, so every use of the dispatcher is a jump.
        assert!(!assembly.contains("callq\tlx_dispatch"), "{assembly}");
        parts.push(Part {
            name: format!("lift-part-{:02}", chunk.number),
            objects: vec![object],
            functions: chunk.functions.clone(),
        });
    }
    assert_eq!(parts.len(), 2);
    let table = runner::function_table(&functions, &BTreeSet::new(), &manifest());
    let (table, assembly) = compile(&clang, &root, DISPATCH_TABLE, &table);
    for callee in ["f_", "lx_dynamic_dispatch"] {
        assert!(
            !assembly.contains(&format!("callq\t{callee}")),
            "{assembly}"
        );
        assert!(assembly.contains(&format!("\t{callee}")), "{assembly}");
    }
    let mut objects: Vec<_> = parts.iter().flat_map(|part| part.objects.clone()).collect();
    objects.push(table.clone());
    for split in [false, true] {
        let image = if split {
            let values = crate::lift::runtime::values_object(&clang, &root).unwrap();
            super::link(&clang, &root, &parts, &table, &values)
        } else {
            toolchain::link(&clang, &root, &objects)
        };
        let image = image.unwrap();
        println!("split={split}");
        let used = [10, 1_000, 1_000_000].map(|rounds| stack(&image, rounds));
        assert!(
            used[0].is_some() && used.iter().all(|bytes| *bytes == used[0]),
            "{used:?}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}
