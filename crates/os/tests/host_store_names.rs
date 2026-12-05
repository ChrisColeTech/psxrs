#![allow(clippy::expect_used)]

//! A writable host folder (`HostStore`: save directories, `/temp0`, `/download0`) refuses every
//! change to a name no Windows file can hold, as lookups answer it missing: NotFound (ENOENT),
//! and nothing reaches the disk, so `a:b` never becomes an NTFS alternate stream of `a`.

use std::time::SystemTime;

use os::{HostStore, OpenMode, Store, StoreError};

const FORBIDDEN: [&str; 8] = ["a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "dir\\a"];

fn store(test: &str) -> (HostStore, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("psxrs-names-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("dir")).expect("root");
    std::fs::write(root.join("a"), b"plain").expect("file");
    (HostStore::new(root.clone()), root)
}

#[test]
fn a_name_the_host_cannot_hold_is_never_created() {
    let (store, root) = store("create");
    let create = OpenMode {
        write: true,
        create: true,
        ..OpenMode::default()
    };
    for name in FORBIDDEN {
        let opened = store.open(name, create).err();
        assert_eq!(opened, Some(StoreError::NotFound), "open {name}");
        let made = store.create_directory(name);
        assert_eq!(made, Err(StoreError::NotFound), "mkdir {name}");
        let nested = store.open(&format!("dir/{name}"), create).err();
        assert_eq!(nested, Some(StoreError::NotFound), "open dir/{name}");
    }
    let stream = std::fs::read(root.join("a:b"));
    assert!(stream.is_err(), "no alternate stream of `a`: {stream:?}");
    let mut left: Vec<_> = std::fs::read_dir(&root)
        .expect("root")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    left.sort();
    assert_eq!(left, ["a", "dir"], "nothing new on the disk");
    assert_eq!(std::fs::read(root.join("a")).expect("a"), b"plain");
}

#[test]
fn every_other_change_to_such_a_name_is_not_found() {
    let (store, root) = store("changes");
    let now = [SystemTime::now(); 2];
    for name in FORBIDDEN {
        let missing = Err(StoreError::NotFound);
        assert_eq!(store.remove_file(name), missing, "unlink {name}");
        assert_eq!(store.remove_directory(name), missing, "rmdir {name}");
        assert_eq!(store.rename("a", name), missing, "rename to {name}");
        assert_eq!(store.rename(name, "c"), missing, "rename from {name}");
        assert_eq!(store.set_writable(name, false), missing, "chmod {name}");
        assert_eq!(store.set_times(name, now), missing, "utimes {name}");
        assert_eq!(
            store.list(name).err(),
            Some(StoreError::NotFound),
            "list {name}"
        );
    }
    assert!(root.join("a").is_file(), "`a` was not renamed away");
    let plain = OpenMode {
        write: true,
        create: true,
        ..OpenMode::default()
    };
    assert!(
        store.open("ok.bin", plain).is_ok(),
        "a plain name still works"
    );
}
