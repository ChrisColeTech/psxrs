//! Opt-in (`PSXRS_LIFT_PROBE`): G43, the runner's end with threads in host waits. `teardown.c`
//! ends main while six threads wait in a condition wait and two call the host without pause; the
//! run must end cleanly every time (the host's stop wakes the waiters while the runner ends its
//! threads), in a bounded time, with the image answering mutexes and with the host answering.

use std::time::Duration;

use super::*;

/// The runner before the fix hung at its end in round 16 of 300 (it never answered DONE's
/// end); with it, 300 of 300 end in about 28 ms each.
const ROUNDS: usize = 150;

#[test]
fn the_run_ends_cleanly_with_threads_in_host_waits_every_time() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("psxrs-teardown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title(&root.0, include_str!("teardown.c"));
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
    let devices = Arc::new(Devices {
        graphics: graphics::create(None),
        pad: Arc::default(),
        silent_audio: true,
        test: Some(Arc::new(test)),
    });
    for round in 0..ROUNDS {
        // S7a, the host, and F6 (whose waiters sleep in the runner, not the host) in turn.
        // SAFETY: this opt-in test is the only one that reads or writes the variables.
        unsafe {
            std::env::remove_var("PSXRS_LIFT_MUTEX_IMAGE");
            std::env::remove_var(super::mutexes::SYNC);
            match round % 3 {
                0 => std::env::set_var("PSXRS_LIFT_MUTEX_IMAGE", "1"),
                1 => {}
                _ => std::env::set_var(super::mutexes::SYNC, "1"),
            }
        }
        // A run that does not end is a failure, not a test that waits forever.
        let (sender, ended) = std::sync::mpsc::channel();
        let (package, devices) = (package.clone(), Arc::clone(&devices));
        std::thread::spawn(move || {
            let _ = sender.send(lift_run::execute(&package, true, &devices));
        });
        let result = ended.recv_timeout(Duration::from_secs(10));
        assert_eq!(result, Ok(Ok(())), "round {round}");
    }
    // SAFETY: as above.
    unsafe {
        std::env::remove_var("PSXRS_LIFT_MUTEX_IMAGE");
        std::env::remove_var(super::mutexes::SYNC);
    }
    super::reap::none_left(&package);
}
