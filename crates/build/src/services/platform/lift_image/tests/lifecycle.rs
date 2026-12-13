use super::super::LiftImage;
use super::{hook, install_hook};
use std::process::Command;
use std::sync::Arc;

#[test]
fn detect_legacy_hooks_without_executing_the_runner() {
    let root = std::env::temp_dir().join(format!("mac-hook-abi-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let include = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guests/macos");
    for name in ["legacy", "v2", "imports"] {
        let file = root.join("fixture.c");
        let path = root.join(format!("{name}.dylib"));
        let mut source = String::from(
            "#define WINDOW 0x4000\n#include \"image.h\"\n\
             int lx_runner_run(const LxHost*h,int c){__builtin_trap();}\n",
        );
        if name != "imports" {
            source.push_str("int lx_hook(void){__builtin_trap();}\n");
        }
        if name == "v2" {
            source.push_str("const int lx_runner_lifecycle_v2=2;\n");
        }
        std::fs::write(&file, source).unwrap();
        let output = Command::new("xcrun")
            .args(["clang", "-dynamiclib", "-I"])
            .arg(&include)
            .arg(file)
            .arg("-o")
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let image = LiftImage::open(&path).unwrap();
        assert!(image.stop_signal().is_none(), "legacy image {name}");
        let version = image.lifecycle_v2(&path);
        if name == "legacy" {
            assert!(version.unwrap_err().contains("rebuild"));
        } else {
            assert_eq!(version.unwrap(), name == "v2");
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn callback_keeps_cancellation_distinct_from_both_boolean_answers() {
    let mut registers = [0; 16];
    install_hook(Some(Arc::new(|id, _| match id {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    })));
    let replies = [0, 1, 2].map(|id| {
        // SAFETY: the local register file is exclusively borrowed for each call.
        unsafe { hook(id, registers.as_mut_ptr()) }
    });
    install_hook(None);
    assert_eq!(replies, [0, 1, -1]);
}
