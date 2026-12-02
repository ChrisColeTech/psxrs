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
