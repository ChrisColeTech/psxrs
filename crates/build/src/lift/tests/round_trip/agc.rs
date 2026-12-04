//! Opt-in (`PSXRS_LIFT_PROBE`): the AGC packet builders the image answers (docs/11 S8a), through
//! the real build, runner and host. `agc.c` checks every word against os's packets in full,
//! empty, kept and refilled buffers; it must pass with the host answering every call
//! (`PSXRS_LIFT_AGC_HOST`) and with the image answering, and each call os refuses must end the
//! run with os's refusal either way. The host's call count shows what left the transport.

use super::*;

const HOST_ONLY: &str = "PSXRS_LIFT_AGC_HOST";
const AGC: (char, &str) = ('A', "libSceAgc");
const REFUSED: [(&str, &str); 7] = [
    ("7", "sceAgcDcbSetIndexBuffer"),
    ("8", "sceAgcDcbSetIndexSize_0600"),
    ("2", "sceAgcSetCxRegIndirectPatchAddRegisters"),
    ("3", "sceAgcSetCxRegIndirectPatchSetAddress"),
    ("4", "sceAgcDcbSetCxRegistersIndirect"),
    ("5", "sceAgcDcbContextStateOp_0100"),
    ("6", "sceAgcCbSetShRegisterRangeDirect"),
];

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
fn every_agc_builder_writes_os_words_with_and_without_the_image_answering() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let _environment = super::reap::environment();
    let root = std::env::temp_dir().join(format!("psxrs-agc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = Folder(root);
    let folder = title_with(&root.0, include_str!("agc.c"), &[KERNEL, AGC]);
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
        std::fs::write(folder.join("case.txt"), "1").unwrap();
        let _ = transit::take();
        assert_eq!(
            run(&package, &devices, host_only),
            Ok(()),
            "host only {host_only}"
        );
        calls.push(transit::take().len());
        for (case, name) in REFUSED {
            std::fs::write(folder.join("case.txt"), case).unwrap();
            let stopped = run(&package, &devices, host_only).expect_err("refused");
            assert!(
                stopped.contains(name),
                "case {case}, host only {host_only}: {stopped}"
            );
        }
    }
    eprintln!(
        "agc builders: host calls {} host-only, {} image",
        calls[0], calls[1]
    );
    // 2,000 patches of one packet and about 40 builder calls: only the callback's call, the
    // refusals' and the file reads reach the host when the image answers.
    assert!(calls[0] > 2_000 && calls[1] < 30, "{calls:?}");
}
