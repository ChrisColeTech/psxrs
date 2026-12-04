//! Opt-in (`PSXRS_LIFT_PROBE`): the PS4 Gnm packet writers the image answers, through the real
//! build, runner and host. `gnm.c` checks every word against os's packets and every refusal; it
//! must pass with the host answering every call (`PSXRS_LIFT_GNM_HOST`) and with the image
//! answering. The host's call count shows what left the transport.

use super::*;

const HOST_ONLY: &str = "PSXRS_LIFT_GNM_HOST";
const GNM: (char, &str) = ('G', "libSceGnmDriver");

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
fn every_gnm_writer_writes_os_words_with_and_without_the_image_answering() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _environment = super::reap::environment();
    let root = std::env::temp_dir().join(format!("psxrs-gnm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title_with(&root.0, include_str!("gnm.c"), &[GNM]);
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
    eprintln!(
        "gnm writers: host calls {} host-only, {} image",
        calls[0], calls[1]
    );
    // 2,000 draws and about 60 checked calls: only the refusals (about 20) reach the host when
    // the image answers.
    assert!(calls[0] > 2_000 && calls[1] < 40, "{calls:?}");
}
