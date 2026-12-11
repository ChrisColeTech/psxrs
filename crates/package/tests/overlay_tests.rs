//! A patch over its application: the base is chosen by title id and category, files merge by
//! path with the patch winning, and a lone patch is refused by name. The real pair is opt-in:
//! `PSXRS_DUMP_PS4_PATCH` names a patch package whose application lies beside it.

use std::collections::BTreeSet;
use std::path::Path;

use package::formats::overlay::{Identity, base, uncovered};
use package::model::error::Reason;

fn identity(title_id: &str, category: &str, version: &str) -> Identity {
    Identity {
        title_id: title_id.to_owned(),
        category: category.to_owned(),
        version: version.to_owned(),
    }
}

#[test]
fn the_base_is_the_application_with_the_patch_title_id() {
    let patch = identity("CUSA00001", "gp", "01.11");
    assert!(patch.is_patch() && !patch.is_application());
    let candidates = [
        identity("CUSA00002", "gd", "01.00"), // another title
        identity("CUSA00001", "gp", "01.05"), // an older patch
        identity("CUSA00001", "ac", "01.00"), // add-on content
        identity("CUSA00001", "gd", "01.00"),
    ];
    assert_eq!(base(&patch, &candidates), Some(3));
    assert_eq!(base(&patch, &candidates[..3]), None);
}

#[test]
fn of_several_applications_the_greatest_version_is_the_base() {
    let patch = identity("CUSA00001", "gp", "01.11");
    let candidates = [
        identity("CUSA00001", "gd", "01.00"),
        identity("CUSA00001", "gdk", "01.02"),
        identity("CUSA00001", "gd", "01.02"),
    ];
    assert_eq!(base(&patch, &candidates), Some(1));
}

#[test]
fn the_patch_hides_the_base_at_every_path_it_has() {
    let paths = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    let mut held = BTreeSet::new();
    // The patch's `Media/plugin.prx` could be any file: the application's is hidden either way.
    let patch: Vec<String> = paths(&["eboot.bin", "Media/plugin.prx"]);
    assert_eq!(
        uncovered(&mut held, patch),
        ["Media/plugin.prx", "eboot.bin"]
    );
    let application = paths(&[
        "sce_module/libc.prx",
        "eboot.bin",
        "Media/plugin.prx",
        "Media/other.prx",
    ]);
    assert_eq!(
        uncovered(&mut held, application),
        ["Media/other.prx", "sce_module/libc.prx"]
    );
    assert!(uncovered(&mut held, paths(&["Media/other.prx"])).is_empty());
}

#[test]
fn a_folder_or_a_file_that_is_no_package_is_its_own_single_layer() {
    let folder = std::env::temp_dir().join(format!("psxrs-overlay-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let file = folder.join("notes.txt");
    std::fs::write(&file, b"not a package").expect("file");
    assert_eq!(
        package::services::layers(&folder).expect("folder"),
        std::slice::from_ref(&folder)
    );
    assert_eq!(
        package::services::layers(&file).expect("file"),
        std::slice::from_ref(&file)
    );
    std::fs::remove_dir_all(folder).expect("remove");
}

/// The owner's real pair: the patch resolves to itself over its application, the merged
/// executables are the patch's `eboot.bin` and the application's modules, and the application
/// alone is its own single layer.
#[test]
fn the_real_patch_finds_its_application_beside_it() {
    let Some(path) = std::env::var_os("PSXRS_DUMP_PS4_PATCH").filter(|value| !value.is_empty())
    else {
        println!("skipped: set PSXRS_DUMP_PS4_PATCH to a patch .pkg beside its application");
        return;
    };
    let patch = Path::new(&path);
    let layers = package::services::layers(patch).expect("layers");
    assert_eq!(layers.len(), 2, "{layers:?}");
    assert_eq!(layers[0], patch);
    let own = package::probe(patch).expect("patch probes");
    let under = package::probe(&layers[1]).expect("base probes");
    assert_eq!(own.title_id, under.title_id);
    assert!(
        own.version > under.version,
        "{} {}",
        own.version,
        under.version
    );
    assert_eq!(
        package::services::layers(&layers[1]).expect("base alone"),
        std::slice::from_ref(&layers[1])
    );

    let alone = package::open_executables(&layers[1]).expect("base executables");
    let merged = package::open_executables(patch).expect("merged executables");
    assert_eq!(merged.game.version, own.version);
    let names = |source: &package::ExecutableSource| -> Vec<String> {
        source.files.iter().map(|file| file.path.clone()).collect()
    };
    assert_eq!(names(&merged), names(&alone));
    assert!(merged.files[0].is_main);
    assert_ne!(merged.files[0].bytes, alone.files[0].bytes, "patched eboot");
    assert_eq!(merged.files[1..], alone.files[1..], "the base's modules");
}

#[test]
fn a_missing_base_reads_as_its_own_reason() {
    let error = package::Error::new("patch.pkg", 0, "base package", Reason::MissingBase);
    assert_eq!(
        error.to_string(),
        "patch.pkg: at 0x0, field base package: a patch package needs its application package \
         in the same folder"
    );
}

/// The folder form (docs/13 §6.3): a sibling `-patch` folder is layered by its own `param.sfo`
/// CATEGORY and title id — never by name — and the merged executables are the patch's `eboot.bin`
/// over the base's modules, the same shape as a package patch.
#[test]
fn a_folder_patch_layers_over_its_application_folder() {
    let root = std::env::temp_dir().join(format!("psxrs-folder-patch-{}", std::process::id()));
    let base = root.join("CUSA00001");
    let patch = root.join("CUSA00001-patch");
    let build = |path: &Path, category: &str, version: &str, eboot: &[u8], module: bool| {
        std::fs::create_dir_all(path.join("sce_sys")).expect("sce_sys");
        if module {
            std::fs::create_dir_all(path.join("sce_module")).expect("sce_module");
        }
        std::fs::write(path.join("eboot.bin"), eboot).expect("eboot");
        std::fs::write(path.join("sce_sys/icon0.png"), b"png").expect("icon");
        std::fs::write(
            path.join("sce_sys/param.sfo"),
            sfo(&[
                ("TITLE", "Fixture"),
                ("TITLE_ID", "CUSA00001"),
                ("CATEGORY", category),
                ("APP_VER", version),
                ("CONTENT_ID", "UP0000-CUSA00001_00-0000000000000000"),
            ]),
        )
        .expect("sfo");
        if module {
            std::fs::write(path.join("sce_module/owned.prx"), b"\x7fELFmodule").expect("module");
        }
    };
    build(&base, "gd", "01.00", b"\x7fELFbase", true);
    build(&patch, "gp", "01.04", b"\x7fELFpatch", false);

    let layers = package::services::layers(&base).expect("base layers");
    assert_eq!(layers, [patch.clone(), base.clone()]);
    assert_eq!(
        package::services::layers(&patch).expect("patch layers"),
        layers
    );

    let merged = package::open_executables(&base).expect("merged");
    let paths: Vec<&str> = merged.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["eboot.bin", "sce_module/owned.prx"]);
    assert!(merged.files[0].is_main);
    assert_eq!(
        merged.files[0].bytes, b"\x7fELFpatch",
        "the patch's eboot wins"
    );
    assert_eq!(
        merged.files[1].bytes, b"\x7fELFmodule",
        "the base's modules merge"
    );

    std::fs::remove_dir_all(root).expect("remove");
}

fn sfo(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut values = Vec::new();
    let mut rows = Vec::new();
    for (key, value) in entries {
        let mut row = [0u8; 16];
        row[..2].copy_from_slice(&(keys.len() as u16).to_le_bytes());
        row[2..4].copy_from_slice(&0x0404u16.to_le_bytes());
        row[4..8].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[8..12].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[12..].copy_from_slice(&(values.len() as u32).to_le_bytes());
        rows.extend_from_slice(&row);
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
        values.extend_from_slice(value.as_bytes());
        values.push(0);
    }
    let key_at = 0x14 + rows.len() as u32;
    let data_at = key_at + keys.len() as u32;
    let mut output = b"\0PSF\x01\x01\0\0".to_vec();
    output.extend_from_slice(&key_at.to_le_bytes());
    output.extend_from_slice(&data_at.to_le_bytes());
    output.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    output.extend_from_slice(&rows);
    output.extend_from_slice(&keys);
    output.extend_from_slice(&values);
    output
}
