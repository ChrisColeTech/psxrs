#![cfg(windows)]
#![allow(clippy::expect_used)]

//! `mkdir`, `rename` and `rmdir`, in both forms, never leave a mount that takes writes: a path
//! that would is refused by name, and so is a mount that is not there. What is served read-only
//! does not change.

#[allow(dead_code)]
mod support;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use os::{Backend, Call, Registry};
use support::{QueryArgs, fixture_memory, vec_memory};

const FIRST: u64 = 0x1000;
const SECOND: u64 = 0x1200;
/// Each call's POSIX and kernel form. The last one takes two paths.
const FORMS: [[&str; 2]; 3] = [
    ["JGMio+21L4c", "1-LFLmRFxxM"],
    ["c7ZnT7V1B98", "naInUjYt3so"],
    ["NN01qLRhiqU", "52NcYU9+lEo"],
];
const RENAME: &str = "NN01qLRhiqU";

/// The folder of a game, a save and something beside them that is nobody's to change.
struct Folders(PathBuf);

impl Folders {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("psxrs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in ["game/kept", "save/own", "beside/kept"] {
            std::fs::create_dir_all(root.join(folder)).expect("folder");
        }
        Self(root)
    }

    /// Every folder below one of them.
    fn below(&self, folder: &str) -> Vec<PathBuf> {
        fn walk(at: &Path, found: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(at).expect("read") {
                let path = entry.expect("entry").path();
                found.push(path.clone());
                if path.is_dir() {
                    walk(&path, found);
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.0.join(folder), &mut found);
        found.sort();
        found
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(
    registry: &Registry,
    memory: &Arc<Mutex<Vec<u8>>>,
    nid: &str,
    paths: [&str; 2],
) -> Result<u64, String> {
    for (address, path) in [(FIRST, paths[0]), (SECOND, paths[1])] {
        let mut bytes = [0; 0x200];
        bytes[..path.len()].copy_from_slice(path.as_bytes());
        vec_memory::write(memory, address, &bytes).expect("path");
    }
    let args = QueryArgs {
        integers: vec![FIRST, SECOND],
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &args,
    };
    match registry.call(call) {
        Ok(os::Value::Integer(value)) => Ok(value),
        Ok(os::Value::Float(_)) => Err("a float".to_owned()),
        Err(error) => Err(error.to_string()),
    }
}

#[test]
fn a_path_that_leaves_its_mount_is_refused_by_name_and_changes_nothing() {
    let folders = Folders::new("posix-mounts");
    let vfs = os::Vfs::new(folders.0.join("game"));
    let store = Arc::new(os::HostStore::new(folders.0.join("save")));
    assert!(vfs.add_mount("/savedata0", store).expect("mount"));
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 1 << 32).expect("startup");
    os::register_files(&mut registry, vfs).expect("files");
    let memory = fixture_memory(0x400);
    let before = ["game", "save", "beside"].map(|folder| folders.below(folder));
    let beside = folders.0.join("beside/kept");
    let absolute = format!("/savedata0/{}", beside.display());
    let outside = [
        "/savedata0/../beside/kept",
        "/savedata0/own/../../beside/kept",
        r"/savedata0/..\beside\kept",
        "/savedata0//../beside/kept",
        "/savedata0/C:beside",
        "/app0/../beside/kept",
        absolute.as_str(),
        // relative, so `/app0`'s; a drive never reaches the host's
        "C:/Windows/x",
    ];
    let good = "/savedata0/own";
    for path in outside {
        for nid in FORMS.into_iter().flatten() {
            let error = run(&registry, &memory, nid, [path, good]);
            let error = error.expect_err(path);
            assert!(error.contains("path traversal refused"), "{path}: {error}");
        }
        // a rename's second path is checked as its first is
        for nid in FORMS[2] {
            let error = run(&registry, &memory, nid, [good, path]);
            let error = error.expect_err(path);
            assert!(error.contains("path traversal refused"), "{path}: {error}");
        }
    }
    for (path, reason) in [
        ("/nowhere/x", "mount is not configured"),
        ("/savedata01/x", "mount is not configured"),
        ("/data/x", "mount is not configured"),
    ] {
        for nid in FORMS.into_iter().flatten() {
            let error = run(&registry, &memory, nid, [path, good]);
            let error = error.expect_err(path);
            assert!(error.contains(reason), "{path}: {error}");
        }
        let error = run(&registry, &memory, RENAME, [good, path]);
        assert!(error.expect_err(path).contains(reason), "{path}");
    }
    // the game's own folder is EROFS in the kernel form, for a rename in either direction
    // and so is a relative path, the working directory's (rps5e `app0_rel`)
    for [_, kernel] in FORMS {
        for path in ["/app0/kept", "savedata0/x"] {
            let answer = run(&registry, &memory, kernel, [path, good]);
            assert_eq!(answer, Ok(0x8002_001e), "{kernel} {path}");
        }
    }
    let answer = run(&registry, &memory, FORMS[2][1], [good, "/app0/kept/own"]);
    assert_eq!(answer, Ok(0x8002_001e));
    let after = ["game", "save", "beside"].map(|folder| folders.below(folder));
    assert_eq!(after, before);
}
