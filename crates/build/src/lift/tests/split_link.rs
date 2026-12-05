//! Opt-in (`PSXRS_LIFT_PROBE`: it runs llvm-mingw's clang and llvm-dlltool): a program linked
//! as two parts and an executable, with calls part to part, part to executable and executable
//! to both parts, runs and computes what the same code computes in one image.

use std::path::Path;
use std::process::Command;

use super::*;

const CPU: &str = "typedef struct Cpu { unsigned long long rip, sum; } Cpu;\n\
void f_1000(Cpu *c); void f_2000(Cpu *c); void f_3000(Cpu *c);\n\
void lx_dispatch(Cpu *c); void lx_host_import(Cpu *c, unsigned index);\n\
int lx_return(Cpu *c, unsigned long long slot);\n\
void lx_trace_instruction(Cpu *c);\n";
/// Part 0: calls part 1 directly, then every function of the executable.
const FIRST: &str = "#include \"cpu.h\"\n\
void f_1000(Cpu *c) { c->sum += 1; f_2000(c); lx_host_import(c, 10); }\n\
void f_3000(Cpu *c) { c->sum += 1000; lx_return(c, 100000); lx_trace_instruction(c); }\n";
/// Part 1: reaches part 0 again through the executable's dispatch.
const SECOND: &str = "#include \"cpu.h\"\n\
void f_2000(Cpu *c) { c->sum += 100; c->rip = 0x3000; lx_dispatch(c); }\n";
const TABLE: &str = "#include \"cpu.h\"\n\
void lx_dispatch(Cpu *c) { switch (c->rip) { case 0x1000: f_1000(c); return;\n\
case 0x2000: f_2000(c); return; case 0x3000: f_3000(c); return; } }\n\
int lx_return(Cpu *c, unsigned long long slot) { c->sum += slot; return 0; }\n";
const RUNNER: &str = "#include <stdio.h>\n#include \"cpu.h\"\n\
void lx_host_import(Cpu *c, unsigned index) { c->sum += index; }\n\
void lx_trace_instruction(Cpu *c) { c->sum += 10000; }\n\
int main(void) { Cpu c = {0x1000, 0}; lx_dispatch(&c); printf(\"sum=%llu\\n\", c.sum);\n\
return c.sum == 111111 ? 0 : 1; }\n";

fn compile(clang: &Path, root: &Path, source: &str, object: &str) {
    let output = Command::new(clang)
        .current_dir(root)
        .args(["-O2", "-I.", "-c", source, "-o", object])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_program_linked_as_parts_runs() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let clang = crate::lift::toolchain::clang().unwrap();
    let root = std::env::temp_dir().join(format!("psxrs-split-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("objects")).unwrap();
    for (name, text) in [
        ("cpu.h", CPU),
        ("first.c", FIRST),
        ("second.c", SECOND),
        ("table.c", TABLE),
        ("runner.c", RUNNER),
    ] {
        std::fs::write(root.join(name), text).unwrap();
    }
    for name in ["first", "second", "table"] {
        compile(
            &clang,
            &root,
            &format!("{name}.c"),
            &format!("objects/{name}.o"),
        );
    }
    let parts = [
        Part {
            name: "lift-part-00".to_owned(),
            objects: vec![root.join("objects/first.o")],
            functions: vec![0x1000, 0x3000],
        },
        Part {
            name: "lift-part-01".to_owned(),
            objects: vec![root.join("objects/second.o")],
            functions: vec![0x2000],
        },
    ];
    // what each part links besides its objects: here nothing calls the runtime
    std::fs::write(root.join("runtime.c"), "int lx_no_runtime;\n").unwrap();
    compile(&clang, &root, "runtime.c", "objects/runtime.o");
    let runtime = root.join("objects/runtime.o");
    let executable = link(
        &clang,
        &root,
        &parts,
        &root.join("objects/table.o"),
        &runtime,
    )
    .unwrap();
    assert!(root.join("lift-part-00.dll").is_file());
    assert!(root.join("lift-part-01.dll").is_file());
    let run = Command::new(&executable)
        .current_dir(&root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert_eq!(run.status.code(), Some(0), "{stdout}");
    assert_eq!(stdout.trim(), "sum=111111");
    std::fs::remove_dir_all(root).unwrap();
}
