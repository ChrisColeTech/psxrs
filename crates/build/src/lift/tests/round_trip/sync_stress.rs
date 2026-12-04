//! Opt-in (`PSXRS_LIFT_PROBE`): F6 under load, through the real build, runner and host.
//! `sync_stress.c` runs eight threads on every kind of mutex, trylock and timed lock, a bounded
//! queue on two conditions and a malloc-like free list, with exact counts. It must pass in every
//! round with F6 (the default) and with the host answering (`PSXRS_LIFT_SYNC_HOST`), and end
//! within its watchdog.
//! `PSXRS_SYNC_ROUNDS` sets the rounds (default 10).

use std::time::Duration;

use super::*;

const WATCHDOG: Duration = Duration::from_secs(60);

#[test]
fn eight_threads_keep_every_count_exact_with_f6_and_with_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _environment = super::reap::environment();
    let rounds: usize = std::env::var("PSXRS_SYNC_ROUNDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(10);
    let root = std::env::temp_dir().join(format!("psxrs-sync-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title_with(&root.0, include_str!("sync_stress.c"), &[KERNEL]);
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
    transit::enable();
    for round in 0..rounds {
        let switch = round % 2 == 1;
        // A run that does not end is a failure, not a test that waits forever.
        let (sender, ended) = std::sync::mpsc::channel();
        let (package, devices) = (package.clone(), Arc::clone(&devices));
        let started = Instant::now();
        std::thread::spawn(move || {
            let _ = sender.send(super::mutexes::run_with(&package, &devices, switch));
        });
        let calls = ended.recv_timeout(WATCHDOG);
        assert!(calls.is_ok(), "round {round} ({switch:?}) did not end");
        let took = started.elapsed();
        eprintln!("round {round} {switch:?}: {calls:?} host calls, {took:?}");
    }
    super::reap::none_left(&package);
}
