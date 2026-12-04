//! Every device the crate opens, its tests' included, is on the card `PSXRS_GPU_BUS` names
//! (bus 04 unless set): a run granted one card must never open the other. A device opened by
//! a fixed index, or by another switch, would (2026-12-04: the gpu unit tests opened bus 04
//! during a bus-02 grant). `Context::create_selected` and `device_order::selected_index` are
//! the ways in.

use std::path::Path;

/// What opens a device without the bus.
const FORBIDDEN: [&str; 2] = ["Context::create(PHYSICAL_DEVICE_INDEX", "PSXRS_PRESENT_GPU"];

fn sources(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|it| it == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_device_is_opened_on_the_selected_bus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    sources(&root.join("tests"), &mut files);
    let this = Path::new(file!()).file_name();
    let mut wrong = Vec::new();
    for file in files.iter().filter(|it| it.file_name() != this) {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for pattern in FORBIDDEN {
            if text.contains(pattern) {
                wrong.push(format!("{}: {pattern}", file.display()));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "devices opened without PSXRS_GPU_BUS: {wrong:#?}"
    );
}
