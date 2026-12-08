//! The dispatch trace reads its variable once. The default run checks the text;
//! `PSXRS_LIFT_PROBE` compiles the real runner with llvm-mingw's clang and has several threads
//! make the process's first dispatches together.

use std::process::Command;

use crate::lift::{runner, toolchain};

const THREADS: usize = 16;
const ROUNDS: usize = 4;
/// The threads wait at a gate before their first dispatch. Main then dispatches alone and prints
/// how often those dispatches read the variable.
const PROBE: &str = r#"
#undef main
void lx_dispatch(Cpu*c){if(lx_dispatch_trace!=1)lx_trace_dispatch(c);}
static volatile LONG waiting;static HANDLE gate;
static unsigned __stdcall first(void*value){Cpu c={0};c.memory_base=(uint64_t)(uintptr_t)guest_base;
 c.memory_size=LX_GUEST_SIZE;for(int i=0;i<16;i++)c.gpr[i]=0x10000;c.gpr[0]=(uint64_t)(uintptr_t)value;
 InterlockedIncrement(&waiting);WaitForSingleObject(gate,INFINITE);
 for(int i=0;i<ROUNDS;i++){c.rip=0x400000;lx_dispatch(&c);c.rip=0x400010;lx_dispatch(&c);}return 0;}
int main(void){HANDLE all[THREADS];if(reserve_guest()||!commit_guest(0x10000,0x1000,PAGE_READWRITE))return 2;
 gate=CreateEventA(0,1,0,0);for(int i=0;i<THREADS;i++)all[i]=(HANDLE)_beginthreadex(0,0,first,(void*)(uintptr_t)(i+1),0,0);
 while(waiting<THREADS)Sleep(1);SetEvent(gate);if(WaitForMultipleObjects(THREADS,all,1,20000)!=WAIT_OBJECT_0)return 3;
 long before=reads;Cpu c={0};c.memory_base=(uint64_t)(uintptr_t)guest_base;c.memory_size=LX_GUEST_SIZE;
 for(int i=0;i<16;i++)c.gpr[i]=0x10000;c.gpr[0]=0x99;for(int i=0;i<1000;i++){c.rip=0x400010;lx_dispatch(&c);}
 c.rip=0x400000;lx_dispatch(&c);printf("READS %ld\n",reads-before);return 0;}
"#;
/// Counts the reads, and lets every thread that comes to the first one arrive before it ends.
const COUNTED: &str = r#"
static volatile LONG reads;
static char*counted(const char*name){InterlockedIncrement(&reads);Sleep(20);return getenv(name);}
#define getenv counted
"#;

fn source() -> String {
    runner::source(&manifest(), 0x40_0000).unwrap()
}

fn manifest() -> relinker::NativeManifest {
    let json = serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS4", "title": "t", "title_id": "TEST00005",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": 0x40_0000,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    serde_json::from_value(json).unwrap()
}

/// The runner's spelling of the address store, the state store and the state's declaration: the
/// Windows runner's `Interlocked*`, the macOS runner's `__atomic_*` (`runner_macos_c`).
#[cfg(windows)]
const STORES: (&str, &str, &str) = (
    "InterlockedExchange64(&dispatch_address,",
    runner::EVERY_DISPATCH.0,
    "volatile LONG lx_dispatch_trace;",
);
#[cfg(not(windows))]
const STORES: (&str, &str, &str) = (
    "__atomic_store_n(&dispatch_address,",
    "__atomic_store_n(&lx_dispatch_trace,v?2:1,",
    "volatile long lx_dispatch_trace;",
);

#[test]
fn a_dispatch_checks_a_stored_state_before_anything_else() {
    let source = source();
    let hook =
        "void lx_trace_dispatch(Cpu*c){if(lx_dispatch_trace==1||!dispatch_traced(c->rip))return;";
    assert!(source.contains(hook));
    let address = source.find(STORES.0);
    let state = source.find(STORES.1);
    assert!(
        address.unwrap() < state.unwrap(),
        "the address is stored first"
    );
}

/// LIFT-SPEED item 6: an untraced dispatch makes no call; the table tests the state inline.
#[test]
fn the_table_calls_the_trace_only_when_it_is_not_off() {
    let table = runner::function_table(&[], &Default::default(), &manifest());
    assert!(table.contains(
        "void lx_dispatch(Cpu*c){if(__builtin_expect(lx_dispatch_trace!=1,0))lx_trace_dispatch(c);"
    ));
    assert!(source().contains(STORES.2));
}

#[test]
fn first_dispatches_on_many_threads_read_one_setting_and_trace_the_same_lines() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let clang = toolchain::clang().unwrap();
    let root = std::env::temp_dir().join(format!("psxrs-dispatch-trace-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let begin = "#define LX_SENTINEL";
    let counted = source().replacen(begin, &format!("{COUNTED}#define main unused\n{begin}"), 1);
    let sizes = format!("#define THREADS {THREADS}\n#define ROUNDS {ROUNDS}\n");
    let unwind = translator::emit_unwind(&[]);
    let runner = format!("{sizes}{counted}{PROBE}{unwind}");
    std::fs::write(root.join("runner.c"), runner).unwrap();
    std::fs::write(root.join("psxrs_cpu.h"), translator::runtime_header()).unwrap();
    let image = toolchain::link(&clang, &root, &[]).unwrap();
    // A value that does not parse is address 0, as before, and so is an empty one.
    for (value, matches) in [
        (None, false),
        (Some("0x400000"), true),
        (Some("400000"), true),
        (Some("0x500000"), false),
        (Some("nothing"), false),
        (Some(""), false),
    ] {
        let mut command = Command::new(&image);
        command.env_remove("PSXRS_LIFT_DISPATCH_TRACE");
        if let Some(value) = value {
            command.env("PSXRS_LIFT_DISPATCH_TRACE", value);
        }
        let output = command.output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let errors = String::from_utf8(output.stderr).unwrap();
        println!("{value:?}: {} {}", output.status, text.trim());
        assert!(output.status.success(), "{value:?} {errors}");
        assert_eq!(text.trim(), "READS 0", "{value:?}");
        let expected = if matches { THREADS * ROUNDS + 1 } else { 0 };
        assert_eq!(
            errors.matches("lift dispatch thread=").count(),
            expected,
            "{errors}"
        );
        // Lines of several threads may run into each other; the last one is written alone.
        let rest = ",10000".repeat(15);
        let line =
            format!("lift dispatch thread=0 rip=400000 gpr=99{rest} r6mem=0,0,0 r3state=0,0");
        assert_eq!(
            errors.lines().last() == Some(line.as_str()),
            matches,
            "{errors}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}
