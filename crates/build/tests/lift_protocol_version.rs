#![cfg(windows)]
//! The real `psxrs-build lift-run` refuses a package whose image speaks another version of the
//! protocol, before it starts it. Protocol 2 requires a recorded version; unrecorded images
//! belong to protocol 1. The other lifecycle fixtures record the current protocol, 3.

#![allow(clippy::expect_used)]

mod lift_package;

/// The package of `lift_fault.rs`, recording `version`.
fn run(version: u32) -> (Option<i32>, String) {
    let nids = ["188x57JYp0g", "Zxa0VhQVTsk", "zz-not-there"];
    let root = lift_package::package("waiting_main", &nids);
    let path = root.join("manifest.json");
    let text = std::fs::read(&path).expect("manifest");
    let mut manifest: serde_json::Value = serde_json::from_slice(&text).expect("json");
    manifest["link"] = serde_json::json!({
        "protocol": version, "code": 1, "entry": 0, "addends": [0, 0, 0], "image": ""
    });
    std::fs::write(&path, manifest.to_string()).expect("manifest");
    let (status, text) = lift_package::run(&root);
    (status.code(), text)
}

#[test]
fn an_image_of_another_protocol_version_is_not_started() {
    for version in [1, 2, 4] {
        let (code, text) = run(version);
        assert_eq!(code, Some(1), "{text}");
        assert!(text.contains("different versions"), "{text}");
        assert!(!text.contains("zz-not-there"), "the guest ran: {text}");
    }

    let (code, text) = run(3);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("stopped at Unimplemented"), "{text}");
}
