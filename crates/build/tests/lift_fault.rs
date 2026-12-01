//! The real `psxrs-build lift-run` on a guest whose second thread calls a function that is not
//! implemented while main waits (`guests/waiting_main.rs`). Neptunia x SK stood still like
//! that, without a word.

#![allow(clippy::expect_used)]

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use sha2::{Digest, Sha256};

/// Far more than the run needs; the old code never ended.
const LIMIT: Duration = Duration::from_secs(30);

/// A lifted package whose `lift-image.exe` is the test's guest.
fn package(root: &Path) {
    std::fs::create_dir_all(root).expect("package folder");
    let image = root.join("lift-image.exe");
    let guest = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guests/waiting_main.rs");
    let compiled = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition", "2024", "-o"])
        .args([&image, &guest])
        .status()
        .expect("rustc");
    assert!(compiled.success());
    // one segment at 0x1000: process parameters of size 0, so every memory size is the default
    let mut module = vec![0; 28];
    module[24] = 1;
    module.extend(0x1000u64.to_le_bytes());
    module.extend(8u64.to_le_bytes());
    module.extend([0; 16 + 8]);
    std::fs::write(root.join("module"), module).expect("module");
    let digest = Sha256::digest(std::fs::read(&image).expect("image"));
    let hash: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let import = |nid: &str| {
        json!({
            "requester": "eboot.bin", "slot": 0, "nid": nid, "library": "libkernel",
            "module": "libkernel", "resolution": "missing", "provider": null, "symbol_kind": 2
        })
    };
    let manifest = json!({
        "schema": 1, "backend": "lift", "title_id": "", "functions": 0, "instructions": 0,
        "conservative_functions": 0, "conservative_instructions": 0,
        "excluded_weak_functions": 0, "excluded_weak_instructions": 0,
        "demand_functions": 0, "demand_instructions": 0, "exclusions": [],
        "proven_jump_table_targets": 0, "proven_only_functions": 0,
        "proven_only_instructions": 0, "chunks": 0, "objects": 0, "modules": [],
        // sceKernelCreateSema, sceKernelWaitSema and a function nothing implements, in this order
        "imports": [import("188x57JYp0g"), import("Zxa0VhQVTsk"), import("zz-not-there")],
        "exports": [],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": 0,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": 0x1000, "main_stack_size": 0x10_0000, "boundary": null
        },
        "runtime_modules": [{
            "path": "eboot.bin", "main": true, "original_base": 0, "selected_base": 0x1000,
            "entry": 0, "tls_slot": null, "tls": null, "initializer": null, "finalizer": null,
            "output": "module", "sha256": "", "segments": []
        }],
        "unsupported": [], "cache_hits": 0, "cache_misses": 0, "output_sha256": hash,
        "output_bytes": 0, "hashes": {}, "elapsed_ms": {}
    });
    std::fs::write(root.join("manifest.json"), manifest.to_string()).expect("manifest");
}

#[test]
fn a_failed_import_on_another_thread_is_printed_and_ends_the_run() {
    let root = std::env::temp_dir().join(format!("psxrs-lift-fault-{}", std::process::id()));
    package(&root);
    let log = root.join("stderr.txt");
    let mut run = Command::new(env!("CARGO_BIN_EXE_psxrs-build"))
        .args(["lift-run".as_ref(), root.as_os_str()])
        .env("PSXRS_X5_CONTINUE", "1")
        .env_remove("PSXRS_X5_IMPORT_TRACE")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).expect("log"))
        .spawn()
        .expect("psxrs-build");
    let start = Instant::now();
    let status = loop {
        if let Some(status) = run.try_wait().expect("status") {
            break Some(status);
        }
        if start.elapsed() > LIMIT {
            run.kill().expect("kill");
            run.wait().expect("wait");
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let text = std::fs::read_to_string(&log).expect("log text");
    let status = status.unwrap_or_else(|| panic!("the run did not end; it printed {text:?}"));
    assert_eq!(status.code(), Some(1), "{text}");
    // lift-run has the guest's end behind it, so its folder can go
    std::fs::remove_dir_all(&root).expect("remove the package");

    let reason = "Unimplemented libkernel:zz-not-there:zz-not-there: no sourced implementation";
    let expected = format!(
        "lift import failed: library=libkernel function=zz-not-there nid=zz-not-there thread=2 \
         caller=0x140849e89 reason={reason}\n\
         psxrs-build: lift guest stopped at {reason}\n"
    );
    assert_eq!(text, expected, "main's released wait is not a fault");
}
