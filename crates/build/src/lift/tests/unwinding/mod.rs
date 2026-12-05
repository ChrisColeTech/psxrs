//! Opt-in (`PSXRS_LIFT_PROBE`): C++ exceptions and `longjmp` in real compiled code for the
//! guest's ABI (`cases.cpp`), with a small guest-side unwinder (`unwinder.c`), against the host
//! CPU (`native.c`). The lifted side is the real runner and dispatchers, as one image and as two
//! DLLs, with whole functions and with every function in pieces. It also runs the cases on eight
//! guest threads, and checks the stops and the host stack used.

mod program;

use std::path::{Path, PathBuf};
use std::process::Command;

use program::{Program, bounded, tool};
use translator::{EmitOptions, emit_chunks};

use super::Part;
use crate::constants::compile::DISPATCH_TABLE;
use crate::lift::{runner, toolchain};

const CASES: &str = "0 0 0 1 1 0 1 1 1 9 2 0 2 6 3 0 3 6 4 0 5 0 6 0 7 0 8 200 9 0 9 1 9 40 \
                     10 200 11 200 12 0 13 0 14 0 15 20 16 200 17 1 17 4 18 0 18 1";
/// Each loop, and the most rounds it runs: these use the same host stack for any number.
const LOOPS: [(u32, u32); 4] = [(8, 500), (10, 20_000), (11, 20_000), (16, 20_000)];
/// Cases that must stop, in one process; the class, and what the report says.
const STOPS: [(&str, u32, &str); 4] = [
    ("33 0 34 0", 8, "past the host code that called the guest"),
    ("35 0", 9, "to or from another stack"),
    ("36 0", 9, "to or from another stack"),
    ("37 0", 10, "to a place that cannot be entered"),
];

/// Runs the cases in `CASES` from a host root each, or `THREADS` guest threads of them, and prints
/// what they saw. The host's MXCSR is the same after each, and the host stack each used is
/// measured at every dispatch and every transfer. Case 34 starts lower on the stack.
const DRIVER: &str = r#"
static int drive(Cpu*c){char*at=getenv("CASES");if(!at)return 0;uint64_t stack=c->gpr[4];
 int count=getenv("THREADS")?atoi(getenv("THREADS")):0;
 for(char*end;;at=end){uint64_t number=strtoull(at,&end,0);if(end==at)break;uint64_t n=strtoull(end,&end,0);
  if(count){uint64_t ids[16],more[3]={n,0,0},value;for(int i=0;i<count;i++)if(spawn_guest(GUEST_ENTRY,number,more,0x100000,0,&ids[i]))_exit(4);
   for(int i=0;i<count;i++){int halted=1;if(join_guest(ids[i],&value,&halted)||halted)_exit(5);output("CASE %llu %llu %llx\n",(unsigned long long)number,(unsigned long long)n,(unsigned long long)value);}
   continue;}
  c->gpr[4]=number==34?stack-0x1000:stack;c->gpr[7]=number;c->gpr[6]=n;top=low=(uintptr_t)__builtin_frame_address(0);
  unsigned own=_mm_getcsr();_mm_setcsr(0x3fa0);run_at(c,GUEST_ENTRY);unsigned after=_mm_getcsr();_mm_setcsr(own);
  if(after!=0x3fa0)output("MXCSR %x\n",after);
  if(c->halted){output("STOP %llu class=%u at=%llx\n",(unsigned long long)number,c->unsupported_class,(unsigned long long)c->unsupported_address);return 1;}
  output("CASE %llu %llu %llx\n",(unsigned long long)number,(unsigned long long)n,(unsigned long long)c->gpr[0]);
  output("STACK %llu\n",(unsigned long long)(top-low));}
 return 1;}
int main(void){"#;
const MEASURE: &str = "static __thread uintptr_t top,low;\n\
    __attribute__((noinline)) void lx_measure(void){\
    uintptr_t here=(uintptr_t)__builtin_frame_address(0);if(here<low)low=here;}\n\
    void lx_trace_dispatch(Cpu*c){lx_measure();";

fn changed(text: String, changes: &[(&str, &str)]) -> String {
    changes.iter().fold(text, |text, (from, to)| {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text.replace(from, to)
    })
}

fn manifest(entry: u64) -> relinker::NativeManifest {
    let json = serde_json::json!({
        "schema": 1, "backend": "lift", "console": "PS4", "title": "t", "title_id": "TEST00007",
        "image_sha256": "", "modules": [], "exports": [], "imports": [], "patches": [],
        "fallbacks": [],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": entry,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    serde_json::from_value(json).unwrap()
}

/// The real runner, with the driver and the guest's image in place of a title's modules. Key
/// destructors need a `lift-run` to ask, so threads do not run them.
fn runner_source(manifest: &relinker::NativeManifest, entry: u64) -> String {
    let load = "if(!commit_guest(GUEST_BASE,GUEST_SIZE,PAGE_READWRITE))return 3;\
                memcpy(guest_base+GUEST_BASE,guest_image,sizeof guest_image);";
    let source = format!(
        "#include \"guest.h\"\n{}",
        runner::source(manifest, entry).unwrap()
    );
    let changes = [
        ("void lx_trace_dispatch(Cpu*c){", MEASURE),
        runner::EVERY_DISPATCH,
        ("if(load_modules())return 3;", load),
        ("int continuing=", "if(drive(&c))return 0;int continuing="),
        ("int main(void){", DRIVER),
        ("run_key_destructors(c,base);", ""),
    ];
    changed(source, &changes)
}

/// The lifted program as an executable, with or without its functions in two DLLs.
fn lifted(clang: &Path, root: &Path, program: &mut Program, pieces: bool) -> [PathBuf; 2] {
    let functions = program.functions(pieces);
    let (entry, points) = (program.symbol("guest_case"), &program.points);
    let manifest = manifest(entry);
    let header = translator::runtime_header();
    let declarations = translator::emit_function_declarations(&functions);
    std::fs::write(root.join("psxrs_cpu.h"), header + &declarations).unwrap();
    std::fs::write(root.join("runner.c"), runner_source(&manifest, entry)).unwrap();
    let options = EmitOptions {
        functions_per_chunk: functions.len().div_ceil(2),
        resume_points: points.clone(),
        declarations_per_chunk: false,
        ..EmitOptions::default()
    };
    let compile = |name: &str, text: &str| {
        let source = root.join("generated").join(name);
        std::fs::write(&source, text).unwrap();
        let object = root.join("objects").join(format!("{name}.o"));
        let mut command = Command::new(clang);
        let command = command.args(toolchain::flags(&source)).args(["-I.", "-c"]);
        let (code, text) = bounded(command.arg(&source).arg("-o").arg(&object), root, 120);
        assert_eq!(code, Some(0), "{text}");
        object
    };
    let parts: Vec<Part> = emit_chunks(&functions, &options)
        .unwrap()
        .into_iter()
        .map(|chunk| Part {
            name: format!("lift-part-{:02}", chunk.number),
            objects: vec![compile(&format!("chunk_{}.c", chunk.number), &chunk.c)],
            functions: chunk.functions,
        })
        .collect();
    assert_eq!(parts.len(), 2);
    let enter = "int lx_return(Cpu*c,uint64_t slot,uint64_t back,uint64_t site){for(;;){";
    let measured = format!("void lx_measure(void);\n{enter}lx_measure();");
    let table = runner::function_table(&functions, points, &manifest);
    let table = compile(DISPATCH_TABLE, &changed(table, &[(enter, &measured)]));
    let mut objects: Vec<_> = parts.iter().flat_map(|part| part.objects.clone()).collect();
    objects.push(table.clone());
    let single = toolchain::link(clang, root, &objects).unwrap();
    let alone = root.join("one-image.exe");
    std::fs::rename(single, &alone).unwrap();
    let values = crate::lift::runtime::values_object(clang, root).unwrap();
    [
        alone,
        super::link(clang, root, &parts, &table, &values).unwrap(),
    ]
}

fn run(image: &Path, root: &Path, cases: &str, threads: u32) -> (Option<i32>, String) {
    let mut command = Command::new(image);
    command.env("CASES", cases);
    if threads > 0 {
        command.env("THREADS", threads.to_string());
    }
    let (code, text) = bounded(&mut command, root, 60);
    assert!(!text.contains("MXCSR"), "{text}");
    (code, text)
}

fn only<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
    text.lines()
        .filter(|line| line.starts_with(start))
        .collect()
}

/// The host stack that `rounds` of a case used, after it ended as the host CPU did.
fn stack(image: &Path, root: &Path, native: &Path, case: u32, rounds: u32) -> u64 {
    let cases = format!("{case} {rounds}");
    let (_, text) = run(image, root, &cases, 0);
    let expected = tool(native, root, &cases.split(' ').collect::<Vec<_>>());
    assert_eq!(only(&text, "CASE"), only(&expected, "CASE"), "{text}");
    text.split("STACK ").nth(1).unwrap().trim().parse().unwrap()
}

#[path = "checks.rs"]
mod checks;
