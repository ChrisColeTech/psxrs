//! Opt-in (`PSXRS_LIFT_PROBE`): the yields the image answers, through the real build, runner and
//! host. `yields.c` must pass with the host answering every call (`PSXRS_LIFT_YIELD_HOST`) and
//! with the image answering; the host's call count shows what left the transport.

use super::*;

const HOST_ONLY: &str = "PSXRS_LIFT_YIELD_HOST";

fn run(package: &std::path::Path, devices: &Devices, host_only: bool) -> Result<(), String> {
    // SAFETY: this opt-in test is the only one that reads or writes the variable; the image
    // started next inherits it.
    unsafe {
        match host_only {
            true => std::env::set_var(HOST_ONLY, "1"),
            false => std::env::remove_var(HOST_ONLY),
        }
    }
    lift_run::execute(package, true, devices)
}

#[test]
fn yields_answer_zero_with_and_without_the_image_answering() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _environment = super::reap::environment();
    let root = std::env::temp_dir().join(format!("psxrs-yields-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title_with(&root.0, include_str!("yields.c"), &[KERNEL]);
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
    let mut calls = Vec::new();
    for host_only in [true, false] {
        let _ = transit::take();
        let ran = run(&package, &devices, host_only);
        assert_eq!(ran, Ok(()), "host only {host_only}");
        calls.push(transit::take().len());
    }
    let (host, image) = (calls[0], calls[1]);
    eprintln!("yields: host calls {host} host-only, {image} image");
    // 4,000 yields: none reaches the host when the image answers.
    assert!(calls[0] >= 4_000 && calls[1] < 10, "{calls:?}");
}
