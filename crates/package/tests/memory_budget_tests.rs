#![allow(clippy::expect_used)]

//! The memory budget a `param.json` source gets: 13,824 MiB of title memory, the flexible pool
//! the title names (GTA VI: 312,475,648 bytes) or 1 GiB, the rest direct.

use package::formats::kernel_json;
use package::services::memory_budget::{MemoryBudget, budget};

const TITLE_BYTES: u64 = 13_824 << 20;

#[test]
fn the_flexible_size_is_read_from_the_kernel_object() {
    let named = br#"{"kernel":{"appSizeInGib":320,"flexibleMemorySize":312475648}}"#;
    assert_eq!(
        kernel_json::flexible_memory_size("param.json", named).expect("parses"),
        Some(312_475_648)
    );
    for absent in [
        &br#"{"kernel":{"appSizeInGib":320}}"#[..],
        br#"{"titleId":"X"}"#,
    ] {
        assert_eq!(
            kernel_json::flexible_memory_size("param.json", absent).expect("parses"),
            None
        );
    }
}

#[test]
fn a_bad_flexible_size_names_the_field() {
    for bad in [
        &br#"{"kernel":{"flexibleMemorySize":"big"}}"#[..],
        br#"{"kernel":{"flexibleMemorySize":0}}"#,
        br#"{"kernel":{"flexibleMemorySize":4097}}"#,
        br#"{"kernel":{"flexibleMemorySize":-16384}}"#,
    ] {
        let error = kernel_json::flexible_memory_size("param.json", bad).expect_err("refused");
        assert_eq!(error.field, "kernel.flexibleMemorySize");
    }
    let error = kernel_json::flexible_memory_size("param.json", b"not json").expect_err("refused");
    assert_eq!(error.field, "JSON");
}

#[test]
fn the_budget_splits_the_title_memory() {
    let named = br#"{"kernel":{"flexibleMemorySize":312475648}}"#;
    assert_eq!(
        budget("param.json", named).expect("budget"),
        MemoryBudget {
            flexible: 312_475_648,
            direct: TITLE_BYTES - 312_475_648,
        }
    );
    assert_eq!(
        budget("param.json", b"{}").expect("budget"),
        MemoryBudget {
            flexible: 1 << 30,
            direct: TITLE_BYTES - (1 << 30),
        }
    );
    // A flexible pool as large as the whole title memory leaves no direct memory: refused.
    let all = format!(r#"{{"kernel":{{"flexibleMemorySize":{TITLE_BYTES}}}}}"#);
    let error = budget("param.json", all.as_bytes()).expect_err("refused");
    assert_eq!(error.field, "kernel.flexibleMemorySize");
}

/// A folder with `sce_sys/param.json` has a budget; one with `param.sfo` leaves it to the
/// executable's process parameters.
#[test]
fn a_folder_source_is_read_by_its_metadata() {
    let root = std::env::temp_dir().join(format!("psxrs-budget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(&sys).expect("sce_sys");
    std::fs::create_dir_all(root.join("sce_module")).expect("modules");
    std::fs::write(root.join("eboot.bin"), b"\x7fELF").expect("eboot");
    std::fs::write(sys.join("icon0.png"), b"\x89PNG").expect("icon");
    std::fs::write(
        sys.join("param.json"),
        br#"{"titleId":"PPSA00001","contentId":"UP0000-PPSA00001_00-0000000000000000","contentVersion":"01.000.000","kernel":{"flexibleMemorySize":268435456},"localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Budget Fixture"}}}"#,
    )
    .expect("param");
    let found = package::services::memory_budget(&root).expect("budget");
    assert_eq!(
        found,
        Some(MemoryBudget {
            flexible: 268_435_456,
            direct: TITLE_BYTES - 268_435_456,
        })
    );
    std::fs::remove_dir_all(root).expect("remove");
}
