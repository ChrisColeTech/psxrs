#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use super::root;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("psxrs-app0-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(path.join("sce_sys")).expect("sce_sys");
    std::fs::write(
        path.join("sce_sys/param.json"),
        br#"{"titleId":"PPSA00001","contentId":"EP0000-PPSA00001_00-FIXTURE000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Fixture"}}}"#,
    )
    .expect("param");
    std::fs::write(path.join("sce_sys/icon0.png"), b"png").expect("icon");
    path
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, bytes).expect("write");
}

/// A build that recorded no source serves no `/app0`.
#[test]
fn no_source_serves_nothing() {
    assert_eq!(root(""), Ok(None));
}

/// A plain folder (its executable at the root) serves `/app0` from the folder itself.
#[test]
fn a_plain_folder_is_its_own_app0() {
    let path = folder("plain");
    write(&path.join("eboot.bin"), b"self");
    assert_eq!(root(&path.to_string_lossy()), Ok(Some(path.clone())));
    std::fs::remove_dir_all(path).expect("remove");
}

/// A dump tool's layout (`app0`, `source`, `sce_sys`) serves its `app0` folder.
#[test]
fn a_dumped_folder_serves_its_app0() {
    let path = folder("dumped");
    std::fs::create_dir_all(path.join("app0")).expect("app0");
    write(&path.join("source/eboot.bin"), b"self");
    assert_eq!(root(&path.to_string_lossy()), Ok(Some(path.join("app0"))));
    std::fs::remove_dir_all(path).expect("remove");
}

/// A source that is no longer readable as a game fails, naming why.
#[test]
fn an_unreadable_source_fails() {
    let path = folder("unreadable");
    let file = path.join("not-a-package.bin");
    write(&file, b"junk");
    assert!(root(&file.to_string_lossy()).is_err());
    std::fs::remove_dir_all(path).expect("remove");
}
