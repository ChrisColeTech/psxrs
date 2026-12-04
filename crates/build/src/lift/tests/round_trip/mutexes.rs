//! Opt-in (`PSXRS_LIFT_PROBE`): the mutex protocol (docs/11 S7a) through the real build, runner
//! and host. `mutexes.c` checks every rule of os's mutex HLE from the guest (types, owners,
//! recursion, trylock, timed lock, destroy, static initializer, POSIX errno form, contention
//! between two threads and a condition wait that releases the mutex). It must pass with the host
//! answering every call (the default) and with the image answering the uncontended ones
//! (`PSXRS_LIFT_MUTEX_IMAGE`); the host's call count shows what the image took off the transport.

use super::*;

const IMAGE: &str = "PSXRS_LIFT_MUTEX_IMAGE";

fn run(package: &std::path::Path, devices: &Devices, host_only: bool) -> usize {
    // SAFETY: this opt-in test is the only one that reads or writes the variable; the image
    // started next inherits it.
    unsafe {
        match host_only {
            true => std::env::remove_var(IMAGE),
            false => std::env::set_var(IMAGE, "1"),
        }
    }
    let _ = transit::take();
    let started = Instant::now();
    assert_eq!(
        lift_run::execute(package, true, devices),
        Ok(()),
        "host only: {host_only}"
    );
    let calls = transit::take().len();
    eprintln!(
        "mutexes, host only {host_only}: {calls} host calls, {:?}",
        started.elapsed()
    );
    calls
}

#[test]
fn every_mutex_rule_holds_with_and_without_the_image_answering() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _alone = super::alone();
    let root = std::env::temp_dir().join(format!("psxrs-mutexes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title(&root.0, include_str!("mutexes.c"));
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
    for _ in 0..3 {
        let host = run(&package, &devices, true);
        let image = run(&package, &devices, false);
        // 10,000 lone rounds of a lock and an unlock, then 2 x 2,000 contended ones: the image
        // answers every lone call; contended calls reach the host while the mutex stays
        // host-managed (until it is free with nobody waiting).
        assert!(host > 28_000, "{host}");
        assert!(host - image >= 20_000, "image {image} host {host}");
    }
    // SAFETY: as in `run`.
    unsafe { std::env::remove_var(IMAGE) };
}
