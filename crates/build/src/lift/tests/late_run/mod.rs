//! Opt-in (`PSXRS_LIFT_PROBE`): a title that loads a module while it runs, from its files to its
//! end. Two real ELF modules (`main.c`, and `late.cpp` with the unwinding test's unwinder) go
//! through discovery, the real build, the real runner and the real host. The package is built
//! once, and runs once for each case that `main.c` has.

pub(super) mod elf;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use relinker::ImportResolution;

use crate::cli::lift_run::{self, families::Devices, graphics};
use crate::lift::{Manifest, build_here, publish, toolchain};

pub(super) const PARAM: &str = r#"{"titleId":"PPSA00009","contentId":"UP0000-PPSA00009_00-0000000000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Late"}}}"#;
#[rustfmt::skip]
pub(super) const FLAGS: [&str; 10] = ["--target=x86_64-linux-gnu", "-O2", "-fPIC", "-ffreestanding",
    "-fvisibility=hidden", "-fno-stack-protector", "-fno-jump-tables", "-fno-vectorize",
    "-fno-slp-vectorize", "-c"];
pub(super) const MAIN: u16 = 0xfe10;
const MODULE: u16 = 0xfe18;
pub(super) const KERNEL: (char, &str) = ('K', "libkernel");
const LATE: (char, &str) = ('L', "libLate");

/// The probes that run the image (here and `round_trip`) share process-wide state: the host's
/// call recorder (`transit`) and the variables their images inherit (`PSXRS_LIFT_SYNC_HOST`,
/// `PSXRS_LIFT_GNM_HOST`, ...). Each holds this while it runs, so the
/// harness never interleaves two of them (one's `transit::take` drained another's calls).
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(super) fn alone() -> std::sync::MutexGuard<'static, ()> {
    ALONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) struct Folder(pub(super) PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn tool(program: &Path, root: &Path, arguments: &[&str]) {
    let output = Command::new(program)
        .args(arguments)
        .current_dir(root)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{arguments:?}: {text}");
}

/// The title's folder. Its late module is in `Media`, under a name that says nothing.
fn title(clang: &Path, root: &Path) -> PathBuf {
    for (name, text) in [
        ("guest.h", include_str!("guest.h")),
        ("main.c", include_str!("main.c")),
        ("late.cpp", include_str!("late.cpp")),
        ("unwinder.c", include_str!("../unwinding/unwinder.c")),
        ("module.ld", include_str!("module.ld")),
    ] {
        std::fs::write(root.join(name), text).unwrap();
    }
    let compile = |extra: &[&str]| tool(clang, root, &[&FLAGS[..], extra].concat());
    // as in a title; the compiler makes none for freestanding C
    compile(&["-fasynchronous-unwind-tables", "main.c", "-o", "main.o"]);
    let exceptions = ["-fexceptions", "-fcxx-exceptions", "-frtti"];
    compile(&[&exceptions[..], &["late.cpp", "-o", "late.o"]].concat());
    let tables = "-fno-asynchronous-unwind-tables";
    compile(&[tables, "unwinder.c", "-o", "unwinder.o"]);
    let beside = |name: &str| clang.with_file_name(name);
    // the compiler's name for it, and the console's
    let names = "__tls_get_addr=vNe1w4diLCs#K#K";
    let rename = ["--redefine-sym", names, "late.o"];
    tool(&beside("llvm-objcopy.exe"), root, &rename);
    #[rustfmt::skip]
    let link = ["-shared", "-s", "-T", "module.ld", "--hash-style=sysv", "--eh-frame-hdr",
        "-Bsymbolic", "-z", "norelro", "-z", "lazy"];
    let lld = beside("ld.lld.exe");
    let main = ["-e", "start", "main.o", "-o", "main.so"];
    tool(&lld, root, &[&link[..], &main[..]].concat());
    #[rustfmt::skip]
    let late = ["-e", "late_start", "-init=late_start", "-fini=late_stop", "late.o", "unwinder.o",
        "-o", "late.so"];
    tool(&lld, root, &[&link[..], &late[..]].concat());

    let folder = root.join("title");
    for name in ["sce_sys", "sce_module", "Media"] {
        std::fs::create_dir_all(folder.join(name)).unwrap();
    }
    let put = |name: &str, bytes: &[u8]| std::fs::write(folder.join(name), bytes).unwrap();
    let read = |name: &str| std::fs::read(root.join(name)).unwrap();
    let objects = ["LATEseen001"];
    let main = elf::console(read("main.so"), MAIN, &[KERNEL, LATE], &[], &objects);
    let late = elf::console(read("late.so"), MODULE, &[KERNEL], &[LATE], &[]);
    put("eboot.bin", &main);
    put("Media/late.prx", &late);
    put("sce_sys/param.json", PARAM.as_bytes());
    put("sce_sys/icon0.png", b"png");
    folder
}

/// What the build says of the two modules, before anything runs.
fn check(manifest: &Manifest) {
    assert_eq!(manifest.runtime_modules.len(), 2);
    let (main, late) = (&manifest.runtime_modules[0], &manifest.runtime_modules[1]);
    assert!(main.main && main.late.is_none());
    assert_eq!(late.path, "Media/late.prx");
    assert_eq!(late.late.as_ref().unwrap().refused, None);
    assert!(manifest.runtime.initializers.is_empty());
    assert!(late.initializer.is_some() && late.finalizer.is_some());
    assert!(late.tls.as_ref().is_some_and(|tls| tls.file_size == 8));
    assert!(manifest.resume.landing_pads > 0);
    let deferred: Vec<_> = manifest
        .imports
        .iter()
        .filter(|import| import.resolution == ImportResolution::Deferred)
        .collect();
    assert!(deferred.len() >= 4);
    for import in deferred {
        assert_eq!(import.provider.as_deref(), Some("Media/late.prx"));
        assert_eq!(import.requester, "eboot.bin");
        let kind = if import.nid == "LATEseen001" { 1 } else { 2 };
        assert_eq!(import.symbol_kind, kind, "{}", import.nid);
    }
}

#[test]
fn a_title_loads_uses_and_unloads_a_module_and_stops_by_name_without_it() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _alone = alone();
    let clang = toolchain::clang().unwrap();
    let root = std::env::temp_dir().join(format!("psxrs-late-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title(&clang, &root.0);
    let package = root.0.join("package");
    let mut manifest = build_here(&folder, &package, 2).unwrap();
    check(&manifest);
    // `main.c` has no C runtime's start, so the build finds no startup boundary. After a run that
    // goes on past it, the host only prints it.
    assert!(manifest.runtime.boundary.is_none());
    manifest.runtime.boundary = Some(relinker::BoundaryManifest {
        name: "none".to_owned(),
        address: 0,
        callsite: 0,
    });
    publish::write_manifest(&package, &manifest).unwrap();
    let shared = front::Shared {
        beside: &[],
        apart: &[],
    };
    let test = front::TestRun::open(&root.0.join("run"), true, shared).unwrap();
    let devices = Devices {
        graphics: graphics::create(None),
        pad: Arc::default(),
        silent_audio: true,
        test: Some(Arc::new(test)),
    };
    let run = |case: &str| {
        std::fs::write(folder.join("case.txt"), case).unwrap();
        lift_run::execute(&package, true, &devices)
    };
    assert_eq!(run("1"), Ok(()));
    for case in ["2", "3", "5"] {
        let error = run(case).expect_err(case);
        for part in [
            "lift guest stopped at",
            "Media/late.prx is not loaded",
            "libLate:YQ0navp+YIc",
        ] {
            assert!(error.contains(part), "case {case}: {error}");
        }
    }
    let error = run("6").expect_err("a start that halts");
    let stop = "lift guest stopped at lift protocol guest call: ERROR";
    assert!(error.contains(stop), "{error}");
    let error = run("4").expect_err("a use of data of a module that is not loaded");
    assert!(error.contains("lift peer exited before DONE"), "{error}");
    assert!(error.contains("0xc0000005"), "an access violation: {error}");
}
