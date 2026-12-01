//! What each lifted program must do.

use super::*;

/// Every case sees what the host CPU sees, alone and on eight guest threads at once.
fn matches_the_host(image: &Path, root: &Path, expected: &str) {
    let expected = only(expected, "CASE");
    assert_eq!(expected.len() * 2, CASES.split_whitespace().count());
    let (code, text) = run(image, root, CASES, 0);
    assert_eq!(only(&text, "CASE"), expected, "{code:?} {text}");
    let (code, text) = run(image, root, CASES, 8);
    let each: Vec<&str> = expected.iter().flat_map(|line| [*line; 8]).collect();
    assert_eq!(only(&text, "CASE"), each, "{code:?} {text}");
}

/// Each refused transfer stops its thread by name, and says where it came from.
fn stops_by_name(image: &Path, root: &Path, program: &Program) {
    for (cases, class, why) in STOPS {
        let (_, text) = run(image, root, cases, 0);
        let stop = format!("class={class} at=");
        assert!(
            only(&text, "STOP").iter().any(|line| line.contains(&stop)),
            "{cases}: {text}"
        );
        let report = only(&text, "lift transfer stopped");
        assert_eq!(report.len(), 1, "{text}");
        println!("{cases}: {}", report[0]);
        assert!(report[0].contains(&format!("{why}: thread=1 class={class} rip=")));
        for field in ["rsp=", "left call=", "slot=", "return=", "stopped at call="] {
            assert!(report[0].contains(field), "{field}: {}", report[0]);
        }
        assert!(!report[0].contains("left call=0 "), "{}", report[0]);
    }
    // Nothing catches it: the guest's own terminate runs, and its trap stops the run.
    let (_, text) = run(image, root, "32 0", 0);
    let expected = format!("STOP 32 class=4 at={:x}", program.symbol("guest_terminate"));
    assert_eq!(only(&text, "STOP"), [expected.as_str()], "{text}");
}

/// The loops use the same host stack for any number of rounds. A `setjmp` called with rsp lower
/// than at the later calls keeps more each round: the known limit.
fn uses_a_fixed_amount_of_stack(image: &Path, root: &Path, native: &Path) {
    for (case, most) in LOOPS {
        let used = [10, 100, most].map(|rounds| stack(image, root, native, case, rounds));
        println!("case {case}: host stack after 10, 100 and {most} rounds: {used:?}");
        assert!(
            used.iter().all(|bytes| *bytes == used[0]),
            "{case}: {used:?}"
        );
    }
    let low = [10, 110, 1_110].map(|rounds| stack(image, root, native, 15, rounds));
    let each = [(low[1] - low[0]) / 100, (low[2] - low[1]) / 1_000];
    println!("setjmp with a lower rsp: {low:?}, {each:?} bytes a round");
    assert!(each[0] > 0 && each[0] == each[1], "{low:?}");
}

#[test]
fn exceptions_and_longjmp_match_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let clang = toolchain::clang().unwrap();
    let root = std::env::temp_dir().join(format!("psxrs-unwinding-{}", std::process::id()));
    for folder in ["generated", "objects"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let mut program = Program::build(&clang, &root);
    println!("landing pads: {}", program.pads);
    assert!(program.pads >= 10);
    let host_state = include_str!("../../../../../translator/tests/data/host_state.h");
    std::fs::write(root.join("host_state.h"), host_state).unwrap();
    std::fs::write(root.join("native.c"), include_str!("native.c")).unwrap();
    tool(&clang, &root, &["-O2", "native.c", "-o", "native.exe"]);
    let native = root.join("native.exe");
    let arguments: Vec<&str> = CASES.split_whitespace().collect();
    let expected = tool(&native, &root, &arguments);
    for pieces in [false, true] {
        for image in lifted(&clang, &root, &mut program, pieces) {
            println!("pieces={pieces} image={:?}", image.file_name().unwrap());
            matches_the_host(&image, &root, &expected);
            stops_by_name(&image, &root, &program);
            uses_a_fixed_amount_of_stack(&image, &root, &native);
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}
