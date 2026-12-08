//! The test-only Berkeley SoftFloat 3e `extF80` oracle (docs/13 §2.4, D-M16): the C compiler and
//! the object list `mac_reference` links against the lifted C. Never part of a lifted image.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The C compiler: `PSXRS_CC`, else Apple's clang under `xcrun` (the arm64 compile needs the SDK).
pub fn compiler() -> Option<Command> {
    if let Some(cc) = std::env::var_os("PSXRS_CC") {
        let parts: Vec<String> = cc
            .to_string_lossy()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let mut cmd = Command::new(parts.first()?);
        cmd.args(&parts[1..]);
        return Some(cmd);
    }
    (cfg!(target_os = "macos")).then(|| {
        let mut cmd = Command::new("xcrun");
        cmd.arg("clang");
        cmd
    })
}

const DEFS: [&str; 7] = [
    "-std=c11",
    "-O2",
    "-DSOFTFLOAT_FAST_INT64",
    "-DSOFTFLOAT_ROUND_ODD",
    "-DINLINE_LEVEL=5",
    "-DSOFTFLOAT_FAST_DIV32TO16",
    "-DSOFTFLOAT_FAST_DIV64TO32",
];

/// The vendored folder and its include flags.
pub fn includes() -> (PathBuf, [String; 2]) {
    let sf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/softfloat");
    let flags = [
        format!("-I{}", sf.display()),
        format!("-I{}", sf.join("include").display()),
    ];
    (sf, flags)
}

/// Compile the SoftFloat sources for `output` without the sanitizer (it has shifts the sanitizer
/// rejects) and return the objects. The lifted C that links them stays sanitized.
pub fn objects(output: &Path) -> Vec<PathBuf> {
    let (sf, includes) = includes();
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&sf)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "c"))
        .collect();
    sources.sort();
    let dir = output.join("softfloat");
    std::fs::create_dir_all(&dir).unwrap();
    let mut objects = Vec::new();
    for source in &sources {
        let object = dir.join(source.file_name().unwrap()).with_extension("o");
        let ok = compiler()
            .unwrap()
            .current_dir(output)
            .args(DEFS)
            .args(&includes)
            .arg("-c")
            .arg(source)
            .arg("-o")
            .arg(&object)
            .status()
            .unwrap();
        assert!(
            ok.success(),
            "softfloat compile failed: {}",
            source.display()
        );
        objects.push(object);
    }
    objects
}
