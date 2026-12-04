//! Opt-in (`PSXRS_LIFT_PROBE`): every mutex rule through the real build, runner and host.
//! `mutexes.c` checks every rule of os's mutex HLE from the guest (types, owners, recursion,
//! trylock, timed lock, destroy, static initializer, POSIX errno form, contention between two
//! threads and a condition wait that releases the mutex). It must pass with F6 answering every
//! call in the runner (the default) and with the host answering (`PSXRS_LIFT_SYNC_HOST`); the
//! host's call count shows what F6 took off the transport.

use super::*;

/// os's implementation for a whole run instead of F6 (`runner_transport_c/sync.rs`).
pub(super) const HOST: &str = "PSXRS_LIFT_SYNC_HOST";

/// Runs with the host answering every mutex and condition call (`host`) or F6, and counts the
/// host's calls.
pub(super) fn run_with(package: &std::path::Path, devices: &Devices, host: bool) -> usize {
    // SAFETY: the opt-in tests that read or write this variable run one at a time; the image
    // started next inherits it.
    unsafe {
        match host {
            true => std::env::set_var(HOST, "1"),
            false => std::env::remove_var(HOST),
        }
    }
    let _ = transit::take();
    let started = Instant::now();
    let ran = lift_run::execute(package, true, devices);
    // SAFETY: as above.
    unsafe { std::env::remove_var(HOST) };
    assert_eq!(ran, Ok(()), "host {host}");
    let calls = transit::take().len();
    eprintln!("host {host}: {calls} host calls, {:?}", started.elapsed());
    calls
}

#[test]
fn every_mutex_rule_holds_with_f6_and_with_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _environment = super::reap::environment();
    let root = std::env::temp_dir().join(format!("psxrs-mutexes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title(&root.0, include_str!("mutexes.c"));
    let package = root.0.join("package");
    let _reaper = super::reap::guard(&package);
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
    for _ in 0..3 {
        // 10,000 lone rounds of a lock and an unlock, then 2 x 2,000 contended ones.
        let host = run_with(&package, &devices, true);
        assert!(host > 28_000, "{host}");
        // F6: no mutex or condition call reaches the host but the makes, the destroys and
        // the attribute calls.
        let f6 = run_with(&package, &devices, false);
        assert!(f6 < 100, "F6 {f6}");
    }
    super::reap::none_left(&package);
}
