use super::*;
use std::fmt::Write;
use std::process::Command;

// Windows-only until M5a: the `functions.c` spelling is a Windows path (docs/13 §4.6).
#[cfg(windows)]
#[test]
fn only_the_dispatch_table_gets_the_table_flags() {
    let table = flags(Path::new(r"C:\stage\generated\functions.c"));
    assert_eq!(table[..FLAGS.len()], FLAGS);
    assert_eq!(table[FLAGS.len()..], TABLE_FLAGS);
    assert_eq!(flags(Path::new("generated/chunk_00000.c")), FLAGS);
    assert_eq!(flags(Path::new("generated/functions.c.bak")), FLAGS);
}

/// The pass that the table flags leave out, as clang's time report names it.
const PLACEMENT: &str = "Branch Probability Basic Block Placement";

/// The processor seconds of a whole compile in clang's time report.
fn processor_seconds(report: &str) -> Option<f64> {
    let (_, whole) = report.split_once("Clang time report")?;
    let (_, total) = whole.split_once("Total Execution Time: ")?;
    total.split_once(" seconds")?.0.parse().ok()
}

/// Opt-in (`PSXRS_LIFT_PROBE`: it runs clang for about half a minute): only the ordinary flags
/// run the pass on a 20,000-case table, and the whole compile takes less than half as long
/// without it. (Another pass could take that time instead, so the first does not show the
/// second.) 6.8 s against 2.1 s were measured. Both are clang's own processor time, which does
/// not count the time it waits for a processor. The compiles take turns, and the best of three
/// counts for each, so a short load cannot slow only one side.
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
    let time = |flags: &[&str], places: bool| -> f64 {
        let output = Command::new(&clang)
            .args(flags)
            .args(["-ftime-report", "-c", "-o"])
            .arg(root.join("functions.o"))
            .arg(&source)
            .output()
            .unwrap();
        let report = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{report}");
        assert_eq!(report.contains(PLACEMENT), places, "{flags:?}: {report}");
        processor_seconds(&report).unwrap_or_else(|| panic!("no whole time: {report}"))
    };
    let (mut ordinary, mut table) = (f64::INFINITY, f64::INFINITY);
    for _ in 0..3 {
        ordinary = ordinary.min(time(&FLAGS, true));
        table = table.min(time(&flags(&source), false));
    }
    std::fs::remove_dir_all(&root).unwrap();
    println!("processor time: {table} s against {ordinary} s");
    assert!(table > 0.0, "the report has no times");
    assert!(table * 2.0 < ordinary, "{table} s against {ordinary} s");
}
