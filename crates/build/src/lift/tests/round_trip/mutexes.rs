//! Opt-in (`PSXRS_LIFT_PROBE`): the mutex protocol (docs/11 S7a) through the real build, runner
//! and host. `mutexes.c` checks every rule of os's mutex HLE from the guest (types, owners,
//! recursion, trylock, timed lock, destroy, static initializer, POSIX errno form, contention
//! between two threads and a condition wait that releases the mutex). It must pass with the host
//! answering every call (the default) and with the image answering the uncontended ones
//! (`PSXRS_LIFT_MUTEX_IMAGE`); the host's call count shows what the image took off the transport.

use super::*;

const IMAGE: &str = "PSXRS_LIFT_MUTEX_IMAGE";
/// F6 (`runner_transport_c/sync.rs`): every mutex and condition call in the runner.
pub(super) const SYNC: &str = "PSXRS_LIFT_SYNC";

/// Runs with `switch` set (none: the host answers every call) and counts the host's calls.
pub(super) fn run_with(
    package: &std::path::Path,
    devices: &Devices,
    switch: Option<&str>,
) -> usize {
    // SAFETY: the opt-in tests that read or write these variables run one at a time; the image
    // started next inherits them.
    unsafe {
        for name in [IMAGE, SYNC] {
            match switch == Some(name) {
                true => std::env::set_var(name, "1"),
                false => std::env::remove_var(name),
            }
        }
    }
    let _ = transit::take();
    let started = Instant::now();
    let ran = lift_run::execute(package, true, devices);
    // SAFETY: as above.
    unsafe {
        std::env::remove_var(IMAGE);
        std::env::remove_var(SYNC);
    }
    assert_eq!(ran, Ok(()), "{switch:?}");
    let calls = transit::take().len();
    eprintln!("{switch:?}: {calls} host calls, {:?}", started.elapsed());
    calls
}

fn run(package: &std::path::Path, devices: &Devices, host_only: bool) -> usize {
    run_with(package, devices, (!host_only).then_some(IMAGE))
}

#[test]
fn every_mutex_rule_holds_with_and_without_the_image_answering() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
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
        let host = run(&package, &devices, true);
        let image = run(&package, &devices, false);
        // 10,000 lone rounds of a lock and an unlock, then 2 x 2,000 contended ones: the image
        // answers every lone call; contended calls reach the host while the mutex stays
        // host-managed (until it is free with nobody waiting).
        assert!(host > 28_000, "{host}");
        assert!(host - image >= 20_000, "image {image} host {host}");
        // F6: every rule holds with no mutex or condition call reaching the host but the
        // makes, the destroys and the attribute calls.
        let sync = run_with(&package, &devices, Some(SYNC));
        assert!(sync < 100, "F6 {sync}");
    }
    super::reap::none_left(&package);
}
