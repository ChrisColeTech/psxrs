//! A lifted package whose image is a small guest of `tests/guests` (Windows: a program that
//! speaks the runner's protocol; macOS: a dylib of `tests/guests/macos` with the runner's C ABI),
//! and a run of the real `psxrs-build lift-run` on it.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use sha2::{Digest, Sha256};

/// Far more than a run needs.
const LIMIT: Duration = Duration::from_secs(30);
/// What lift-run says first on a machine with no audio output device (constants/play.rs).
const NO_AUDIO_DEVICE: &str = "audio is silent: this machine has no audio output device";

/// Writes the package of `tests/guests/<guest>.rs` into a new folder, with one import of
/// libkernel per NID, in this order (which must be their byte order: `lift-run` numbers them so).
pub fn package(guest: &str, nids: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-lift-{guest}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("package folder");
    let image = compile(guest, &root);
    // one segment at 0x1000: process parameters of size 0, so every memory size is the default
    let mut module = vec![0; 28];
    module[24] = 1;
    module.extend(0x1000u64.to_le_bytes());
    module.extend(8u64.to_le_bytes());
    module.extend([0; 16 + 8]);
    std::fs::write(root.join("module"), module).expect("module");
    let digest = Sha256::digest(std::fs::read(&image).expect("image"));
    let hash: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    let import = |nid: &&str| {
        json!({
            "requester": "eboot.bin", "slot": 0, "nid": nid, "library": "libkernel",
            "module": "libkernel", "resolution": "missing", "provider": null, "symbol_kind": 2
        })
    };
    let manifest = json!({
        "link": { "protocol": 3, "code": 2, "entry": 0,
            "addends": vec![0; nids.len()], "image": "" },
        "schema": 1, "backend": "lift", "title_id": "", "functions": 0, "instructions": 0,
        "conservative_functions": 0, "conservative_instructions": 0,
        "excluded_weak_functions": 0, "excluded_weak_instructions": 0,
        "demand_functions": 0, "demand_instructions": 0, "exclusions": [],
        "proven_jump_table_targets": 0, "proven_only_functions": 0,
        "proven_only_instructions": 0, "chunks": 0, "objects": 0, "modules": [],
        "imports": nids.iter().map(import).collect::<Vec<_>>(),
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
    root
}

/// The image's file name in a package (`constants::host::IMAGE`).
#[cfg(windows)]
pub const IMAGE: &str = "lift-image.exe";
#[cfg(not(windows))]
pub const IMAGE: &str = "lift-image.dylib";

/// Windows: the guest is a program of `tests/guests` that speaks the runner's protocol.
#[cfg(windows)]
fn compile(guest: &str, root: &Path) -> PathBuf {
    let image = root.join(IMAGE);
    let guests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guests");
    let compiled = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--edition", "2024", "-o"])
        .args([&image, &guests.join(format!("{guest}.rs"))])
        .status()
        .expect("rustc");
    assert!(compiled.success());
    image
}

/// macOS: the guest is a dylib of `tests/guests/macos` with the runner's C ABI, which
/// `lift-run` loads into itself (docs/13 §3.3), built by Apple clang.
#[cfg(not(windows))]
fn compile(guest: &str, root: &Path) -> PathBuf {
    let image = root.join(IMAGE);
    let guests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guests/macos");
    let compiled = Command::new("xcrun")
        .args(["clang", "-std=c11", "-Wall", "-Werror", "-dynamiclib", "-o"])
        .args([&image, &guests.join(format!("{guest}.c"))])
        .status()
        .expect("xcrun clang");
    assert!(compiled.success());
    image
}

/// Runs the package past the boundary and removes it: its exit status and what it and its guest
/// wrote to stderr. A run that does not end within the limit is stopped and fails the test.
pub fn run(root: &Path) -> (ExitStatus, String) {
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
    // a machine without an audio output device (CI, a disconnected session) says so first
    let text: String = text
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(NO_AUDIO_DEVICE))
        .collect();
    assert!(status.is_some(), "the run did not end; it printed {text:?}");
    let status = status.expect("status");
    // lift-run has the guest's end behind it, so its folder can go
    std::fs::remove_dir_all(root).expect("remove the package");
    (status, text)
}
