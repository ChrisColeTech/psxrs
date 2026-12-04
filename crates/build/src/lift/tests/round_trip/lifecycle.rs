//! The full build/host/runner path, bounded by a subprocess watchdog.
use super::*;
use std::process::Command;
use std::time::Duration;

#[test]
fn slot_host_lifecycle() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _environment = super::reap::environment();
    if std::env::var_os("PSXRS_SLOT_LIFECYCLE_CHILD").is_none() {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "lift::round_trip::lifecycle::slot_host_lifecycle",
                "--nocapture",
            ])
            .env("PSXRS_SLOT_LIFECYCLE_CHILD", "1")
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "lifecycle subprocess: {status}");
                return;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("slot host lifecycle exceeded 30 seconds");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    crate::services::platform::confine_children(false).unwrap();
    let root = std::env::temp_dir().join(format!("psxrs-slot-lifecycle-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title(&root.0, include_str!("lifecycle.c"));
    let package = root.0.join("package");
    let mut manifest = build_here(&folder, &package, 2).unwrap();
    manifest.runtime.boundary = Some(relinker::BoundaryManifest {
        name: "none".to_owned(),
        address: 0,
        callsite: 0,
    });
    publish::write_manifest(&package, &manifest).unwrap();
    let test = front::TestRun::open(
        &root.0.join("run"),
        true,
        front::Shared {
            beside: &[],
            apart: &[],
        },
    )
    .unwrap();
    let devices = Devices {
        graphics: graphics::create(None),
        pad: Arc::default(),
        silent_audio: true,
        test: Some(Arc::new(test)),
    };
    // Repeat to expose workers/mappings kept by a previous run. Each run joins all slot workers.
    let mut baseline = None;
    for round in 0..3 {
        for case in ["1", "2", "3", "4", "5", "6"] {
            std::fs::write(folder.join("case.txt"), case).unwrap();
            let start = Instant::now();
            let result = lift_run::execute(&package, true, &devices);
            match case {
                "1" | "4" => assert_eq!(result, Ok(())),
                "2" | "5" => assert!(result.unwrap_err().contains("SLOTmissing")),
                _ => assert!(result.unwrap_err().contains("0xc0000005")),
            }
            assert!(start.elapsed() < Duration::from_secs(2));
            eprintln!(
                "slot host lifecycle round {round} case {case}: {:?}",
                start.elapsed()
            );
        }
        // Let the EOF reader return as well; it owns no slot worker or mapping.
        std::thread::sleep(Duration::from_millis(20));
        let resources = crate::services::platform::resources();
        eprintln!("slot host lifecycle round {round}: (handles, threads) = {resources:?}");
        if let Some(expected) = baseline {
            assert_eq!(resources, expected, "a completed run retained OS resources");
        } else {
            baseline = Some(resources);
        }
    }
    // The protocol bump rejects an old package before starting its image.
    manifest.link.as_mut().unwrap().protocol = 1;
    publish::write_manifest(&package, &manifest).unwrap();
    assert!(
        lift_run::execute(&package, true, &devices)
            .unwrap_err()
            .contains(crate::constants::relink::OTHER_PROTOCOL)
    );
}
