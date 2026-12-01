use super::*;
use std::fmt::Write;
use std::time::{Duration, Instant};

#[test]
fn only_the_dispatch_table_gets_the_table_flags() {
    let table = flags(Path::new(r"C:\stage\generated\functions.c"));
    assert_eq!(table[..FLAGS.len()], FLAGS);
    assert_eq!(table[FLAGS.len()..], TABLE_FLAGS);
    assert_eq!(flags(Path::new("generated/chunk_00000.c")), FLAGS);
    assert_eq!(flags(Path::new("generated/functions.c.bak")), FLAGS);
}

/// Opt-in (`PSXRS_LIFT_PROBE`: it runs clang for about ten seconds): a 20,000-case table compiles
/// in less than half the time the ordinary flags take (6 to 8 s against 1.9 s measured; a ratio,
/// so a loaded machine slows both sides).
#[test]
fn the_table_flags_avoid_the_quadratic_pass() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let clang = clang().unwrap();
    let root = std::env::temp_dir().join(format!("psxrs-table-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let mut text = String::from("typedef struct Cpu { unsigned long long rip; } Cpu;\n");
    let mut cases = String::new();
    for index in 0..20_000_u64 {
        let address = 0x1_4000_0000 + index * 112;
        let _ = writeln!(text, "void f_{address:x}(Cpu *c);");
        let _ = writeln!(cases, "case 0x{address:x}ull:f_{address:x}(c);return;");
    }
    let _ = writeln!(
        text,
        "void lx_dispatch(Cpu*c){{switch(c->rip){{\n{cases}}}}}"
    );
    let source = root.join(compile::DISPATCH_TABLE);
    std::fs::write(&source, text).unwrap();
    let time = |flags: &[&str]| -> Duration {
        let start = Instant::now();
        let output = Command::new(&clang)
            .args(flags)
            .args(["-c", "-o"])
            .arg(root.join("functions.o"))
            .arg(&source)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{errors}");
        start.elapsed()
    };
    let ordinary = time(&FLAGS);
    let table = time(&flags(&source));
    std::fs::remove_dir_all(&root).unwrap();
    assert!(table * 2 < ordinary, "{table:?} against {ordinary:?}");
}
