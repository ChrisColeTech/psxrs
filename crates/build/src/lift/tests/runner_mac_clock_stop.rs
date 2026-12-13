#![allow(clippy::unwrap_used, clippy::panic)]
//! Run actual translated loops in the Mac dylib. Isolate its fixed mapping and signal
//! handlers in a child test process, with a hard rescue even if the poll is missing.
use crate::cli::lift_run::graphics;
use crate::lift::{runner, runner_macos, runtime, toolchain};
use crate::services::platform::LiftImage;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use translator::{EmitOptions, decode_function, emit_chunks};

const CHILD: &str = "MAC_CLOCK_STOP_CASE";
const FIRST: u64 = 0x400000;
const SIGNAL: u64 = 0x10000;

// Execute the instruction, publish entry with a guest store, test rsp and loop. No
// imports, hooks, sleep calls or dispatcher crossings inside the translated loop.
fn spin(instruction: &[u8], address: u32) -> Vec<u8> {
    let mut code = instruction.to_vec();
    code.extend([0xc7, 0x04, 0x25]);
    code.extend(address.to_le_bytes());
    code.extend([1, 0, 0, 0, 0x48, 0x85, 0xe4, 0x75]);
    code.push(0u8.wrapping_sub(code.len() as u8 + 1));
    code.push(0xc3);
    code
}

fn compile(root: &Path) {
    let manifest = serde_json::from_value(serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS4", "title": "clock", "title_id": "TEST00007",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": FIRST,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    }))
    .unwrap();
    let code = [
        spin(&[0x0f, 0x31], SIGNAL as u32),
        spin(&[0x0f, 0x01, 0xf9], SIGNAL as u32 + 4),
        spin(&[0xf3, 0x90], SIGNAL as u32 + 8),
        // Finite pause, rdtsc, rdtscp and return; unsupported CPUID leaf 7 halts.
        vec![0xf3, 0x90, 0x0f, 0x31, 0x0f, 0x01, 0xf9, 0xc3],
        // Keep the halt report's 24 qwords inside this synthetic guest's stack frame.
        vec![
            0x48, 0x81, 0xec, 0, 1, 0, 0, 0xb8, 7, 0, 0, 0, 0x0f, 0xa2, 0xc3,
        ],
        spin(&[0xf3, 0x90], SIGNAL as u32),
    ];
    let functions: Vec<_> = code
        .iter()
        .enumerate()
        .map(|(i, bytes)| {
            let at = FIRST + 0x100 * i as u64;
            decode_function("clock", bytes, at, at + bytes.len() as u64).unwrap()
        })
        .collect();
    let chunk = emit_chunks(&functions, &EmitOptions::default())
        .unwrap()
        .remove(0);
    let table = runner::function_table(&functions, &Default::default(), &manifest);
    // Select a test entry before dispatch; expose the loop's aligned stores to the
    // test through an acquire load rather than racing a host memcpy against them.
    let source = runner_macos::source(&manifest, FIRST)
        .unwrap()
        .replace(
            "c.rip=0x400000ull;",
            "c.rip=strtoull(getenv(\"MAC_CLOCK_STOP_CASE\"),0,16);",
        )
        .replace("int lx_guest_query(", "int original_query(");
    let read = r#"
int lx_guest_query(uint64_t at,uint64_t size){
 return __atomic_load_n((uint32_t*)(guest_base+at),__ATOMIC_ACQUIRE)!=0;}
"#;
    let write = |file: &str, text: String| std::fs::write(root.join(file), text).unwrap();
    write("psxrs_cpu.h", translator::package_header().unwrap());
    write("guest.c", chunk.c);
    write("functions.c", table);
    write(
        runtime::SOURCE,
        runtime::source(manifest.runtime.guest).unwrap(),
    );
    write("runner.c", source + read);
    let built = Command::new("xcrun")
        .current_dir(root)
        .arg("clang")
        .args(toolchain::FLAGS)
        .args([
            "-dynamiclib",
            "guest.c",
            "functions.c",
            runtime::SOURCE,
            "runner.c",
        ])
        .args(["-o", "clock.dylib"])
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
}

fn run(entry: &str) {
    let path = std::env::current_dir().unwrap().join("clock.dylib");
    let mut image = LiftImage::open(&path).unwrap();
    assert!(image.lifecycle_v2(&path).unwrap());
    image.prepare().unwrap();
    // No input modules: commit the page the demand-target diagnostic reads.
    assert_eq!(image.map(FIRST, 0x4000, 0x4000), Some(FIRST));
    assert_eq!(image.map(SIGNAL, 0x4000, 0x4000), Some(SIGNAL));
    let graphics = graphics::create(None);
    let registry = Arc::new(os::Registry::default());
    assert!(image.stop_signal().is_some());
    if entry == "400500" {
        graphics.close_window().unwrap();
        graphics.stop_mac_on_close(&registry, image);
        assert!(registry.lifecycle_stopped());
        assert_eq!(image.run(|_| None, true), -1);
        assert!(!image.query(SIGNAL, 4), "continued after the first pause");
        return;
    }
    graphics.stop_mac_on_close(&registry, image);
    let main = std::thread::spawn(move || image.run(|_| None, true));
    if entry == "400300" || entry == "400400" {
        assert_eq!(main.join().unwrap(), if entry == "400300" { 0 } else { 1 });
        assert!(!registry.lifecycle_stopped());
        return;
    }
    let index = (u64::from_str_radix(entry, 16).unwrap() - FIRST) / 0x100;
    let entered = |i| {
        let start = Instant::now();
        while !image.query(SIGNAL + i * 4, 4) {
            assert!(start.elapsed() < Duration::from_secs(2), "loop not entered");
            std::thread::yield_now();
        }
    };
    entered(index);
    let worker = image
        .spawn(FIRST + ((index + 1) % 3) * 0x100, 0, 0x100000, false)
        .unwrap();
    entered((index + 1) % 3);
    assert!(!main.is_finished());
    graphics.close_window().unwrap();
    assert!(registry.lifecycle_stopped());
    assert_eq!(main.join().unwrap(), -1);
    assert_eq!(image.join(worker), Some(0));
}

#[test]
fn generated_clock_and_pause_loops_stop_at_window_close() {
    if let Ok(entry) = std::env::var(CHILD) {
        run(&entry);
        return;
    }
    let dir = std::env::temp_dir().join(format!("mac-clock-stop-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    compile(&dir);
    let module = module_path!().split_once("::").unwrap().1;
    let case = format!("{module}::generated_clock_and_pause_loops_stop_at_window_close");
    for entry in ["400300", "400400", "400000", "400100", "400200", "400500"] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .current_dir(&dir)
            .args(["--exact", &case, "--nocapture"])
            .env(CHILD, entry)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() >= Duration::from_secs(5) {
                let _ = child.kill();
                let out = child.wait_with_output().unwrap();
                std::fs::remove_dir_all(&dir).unwrap();
                panic!("bounded rescue at {entry}: {out:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(
            out.status.success() && text.contains("1 passed"),
            "{entry}: {text} {err}"
        );
        assert_eq!(
            err.contains("lift thread halted"),
            entry == "400400",
            "{err}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}
