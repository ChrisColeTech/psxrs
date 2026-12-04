//! Opt-in (`PSXRS_LIFT_BENCH`; run it with `--release`, as the host is in a game): what one
//! import's round trip costs, step by step, through the real build, runner and host. Main
//! (`main.c`) locks and unlocks a mutex 3,000 times each; in case 2 a second thread yield-spins
//! all the while, as Neptunia's thread 104 does. The guest's stamps (`rdtsc`, in rsi and rdx) and
//! the host's (`transit.rs`) are on one clock, and they split each call into: the request's way
//! to the host's reader, the reader's queue, the hand-off to a worker, the call, the answer's
//! write, and the way back to the guest thread.

use std::sync::Arc;
use std::time::Instant;

use super::late_run::{FLAGS, Folder, KERNEL, MAIN, PARAM, elf, tool};
use crate::cli::lift_run::lift_protocol::transit::{self, Record};
use crate::cli::lift_run::{self, families::Devices, graphics};
use crate::lift::{build_here, publish, toolchain};
use crate::services::platform::ticks;

#[cfg(windows)]
mod agc;
#[cfg(windows)]
mod cond_races;
#[cfg(windows)]
mod gnm;
#[cfg(windows)]
mod lifecycle;
#[cfg(windows)]
mod mutexes;
#[cfg(windows)]
mod reap;
#[cfg(windows)]
mod sync_stress;
#[cfg(windows)]
mod teardown;
#[cfg(windows)]
mod yields;

const STEPS: [&str; 7] = [
    "request to slot worker",
    "queue (none for slots)",
    "worker setup",
    "the call",
    "answer written",
    "answer to the guest",
    "whole round trip",
];

fn title(root: &std::path::Path, source: &str) -> std::path::PathBuf {
    title_with(root, source, &[KERNEL])
}

/// A title from `source` that imports from `libraries` (each a character and a name).
fn title_with(
    root: &std::path::Path,
    source: &str,
    libraries: &[(char, &str)],
) -> std::path::PathBuf {
    let clang = toolchain::clang().unwrap();
    std::fs::write(root.join("main.c"), source).unwrap();
    let module = include_str!("../late_run/module.ld");
    std::fs::write(root.join("module.ld"), module).unwrap();
    let tables = "-fasynchronous-unwind-tables";
    tool(
        &clang,
        root,
        &[&FLAGS[..], &[tables, "main.c", "-o", "main.o"]].concat(),
    );
    #[rustfmt::skip]
    let link = ["-shared", "-s", "-T", "module.ld", "--hash-style=sysv", "--eh-frame-hdr",
        "-Bsymbolic", "-z", "norelro", "-z", "lazy", "-e", "start", "main.o", "-o", "main.so"];
    tool(&clang.with_file_name("ld.lld.exe"), root, &link);
    let folder = root.join("title");
    std::fs::create_dir_all(folder.join("sce_sys")).unwrap();
    let main = std::fs::read(root.join("main.so")).unwrap();
    let main = elf::console(main, MAIN, libraries, &[], &[]);
    std::fs::write(folder.join("eboot.bin"), main).unwrap();
    std::fs::write(folder.join("sce_sys/param.json"), PARAM).unwrap();
    std::fs::write(folder.join("sce_sys/icon0.png"), b"png").unwrap();
    folder
}

/// Each step's ticks for main's lock and unlock calls; the last is the whole round trip.
fn steps(records: &[Record], from: u64, to: u64) -> Vec<[u64; 7]> {
    let calls: Vec<&Record> = records
        .iter()
        .filter(|record| record.thread == 1 && (from..to).contains(&record.rsi))
        .collect();
    let span = |early: u64, late: u64| late.saturating_sub(early);
    calls
        .windows(2)
        .map(|pair| {
            let (call, next) = (pair[0], pair[1]);
            [
                span(call.rsi, call.read),
                span(call.read, call.queued),
                span(call.queued, call.worker),
                span(call.worker, call.called),
                span(call.called, call.written),
                span(call.written, next.rdx),
                span(call.rsi, next.rdx),
            ]
        })
        .collect()
}

fn report(case: &str, steps: &[[u64; 7]], per_micro: f64, others: usize, seconds: f64) {
    eprintln!(
        "case {case}: {} calls; other threads' imports {others}",
        steps.len()
    );
    eprintln!(
        "  (the other threads made {:.0} imports a second)",
        others as f64 / seconds
    );
    for (index, name) in STEPS.iter().enumerate() {
        let mut values: Vec<u64> = steps.iter().map(|step| step[index]).collect();
        values.sort_unstable();
        let micros = |ticks: u64| ticks as f64 / per_micro;
        let mean = values.iter().sum::<u64>() as f64 / values.len().max(1) as f64 / per_micro;
        let at = |part: usize| micros(values[(values.len() - 1) * part / 100]);
        eprintln!(
            "  {name:24} median {:7.1} us  mean {mean:7.1}  p90 {:7.1}",
            at(50),
            at(90)
        );
    }
}

#[test]
fn an_imports_round_trip_step_by_step() {
    if std::env::var_os("PSXRS_LIFT_BENCH").is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("psxrs-round-trip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title(&root.0, include_str!("main.c"));
    let package = root.0.join("package");
    let mut manifest = build_here(&folder, &package, 2).unwrap();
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
    transit::enable();
    // The host's round trip: the image must not answer the mutexes itself (S7a; the default).
    // SAFETY: this opt-in benchmark is the only test that reads or writes the variable.
    unsafe { std::env::remove_var("PSXRS_LIFT_MUTEX_IMAGE") };
    for case in ["1", "2"] {
        std::fs::write(folder.join("case.txt"), case).unwrap();
        let (begin, clock) = (ticks(), Instant::now());
        let _ = transit::take();
        assert_eq!(lift_run::execute(&package, true, &devices), Ok(()));
        let (end, seconds) = (ticks(), clock.elapsed().as_secs_f64());
        let per_micro = (end - begin) as f64 / seconds / 1e6;
        let records = transit::take();
        let others = records.iter().filter(|record| record.thread != 1).count();
        let steps = steps(&records, begin, end);
        assert!(steps.len() >= 5_000, "{} calls stamped", steps.len());
        report(case, &steps, per_micro, others, seconds);
    }
    // Case 1 again with the image answering the uncontended mutex calls: the host's calls left.
    // SAFETY: as above.
    unsafe { std::env::set_var("PSXRS_LIFT_MUTEX_IMAGE", "1") };
    std::fs::write(folder.join("case.txt"), "1").unwrap();
    let _ = transit::take();
    let clock = Instant::now();
    assert_eq!(lift_run::execute(&package, true, &devices), Ok(()));
    let seconds = clock.elapsed().as_secs_f64();
    let left = transit::take().len();
    // SAFETY: as above.
    unsafe { std::env::remove_var("PSXRS_LIFT_MUTEX_IMAGE") };
    eprintln!("case 1, image answering: {left} host calls in all, run {seconds:.3} s");
    assert!(
        left < 100,
        "the 6,000 mutex calls stayed in the image: {left} host calls"
    );
}
