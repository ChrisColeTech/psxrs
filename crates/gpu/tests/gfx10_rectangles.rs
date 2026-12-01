#![allow(clippy::expect_used)]

//! The module that makes rectangles, with no device. `gfx10_frame` draws with it.

use std::path::PathBuf;
use std::process::Command;

use gpu::formats::rectangles::module;

/// Where the shader crate's tests look for it too.
fn validator() -> PathBuf {
    if let Some(path) = std::env::var_os("PSXRS_SPIRV_VAL") {
        return path.into();
    }
    let projects = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let projects = projects.ancestors().nth(3).expect("the projects folder");
    projects.join("RecompLauncherEngine/build/tools/vksdk-x/Bin/spirv-val.exe")
}

fn validate(words: &[u32], name: &str) {
    let process = std::process::id();
    let path = std::env::temp_dir().join(format!("psxrs-rectangles-{process}-{name}.spv"));
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    std::fs::write(&path, bytes).expect("a module file");
    let arguments = ["--target-env", "vulkan1.3"];
    let output = Command::new(validator())
        .args(arguments)
        .arg(&path)
        .output();
    let removed = std::fs::remove_file(&path);
    let output = output.expect("spirv-val is required");
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{name}: {message}");
    removed.expect("the module file is removed");
}

/// The module is valid for each number of attributes. Each location is used twice: for what
/// comes in and for what goes out.
#[test]
fn the_module_is_valid_for_any_attributes() {
    for locations in [&[][..], &[0], &[0, 1, 2], &[3, 31]] {
        let words = module(locations);
        validate(&words, &format!("{}-attributes", locations.len()));
        let mut found = Vec::new();
        let mut at = 5;
        while at < words.len() {
            let (count, opcode) = ((words[at] >> 16) as usize, words[at] & 0xffff);
            if let (71, [_, 30, location]) = (opcode, &words[at + 1..at + count]) {
                found.push(*location);
            }
            at += count;
        }
        let twice: Vec<u32> = locations.iter().flat_map(|it| [*it, *it]).collect();
        assert_eq!(found, twice);
    }
}
