#![allow(clippy::expect_used)]

//! `mkdir`, `rename` and `rmdir` as both libraries export them (-1 and errno on failure), and
//! `sleep`.

#[path = "support/title.rs"]
mod title;

use std::sync::Arc;
use std::time::{Duration, Instant};

use title::Title;

const LIBRARIES: [&str; 2] = ["libkernel", "libScePosix"];
const MKDIR: &str = "JGMio+21L4c";
const RENAME: &str = "NN01qLRhiqU";
const RMDIR: &str = "c7ZnT7V1B98";
const FIRST: u64 = 0x1200;
const SECOND: u64 = 0x1300;
const ERRNO: u64 = 0x1030;

#[test]
fn directories_are_made_renamed_and_removed_and_failures_set_errno() {
    let root = std::env::temp_dir().join(format!("psxrs-posix-tree-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("save")).expect("folders");
    let vfs = os::Vfs::new(root.clone());
    let store = Arc::new(os::HostStore::new(root.join("save")));
    assert!(vfs.add_mount("/savedata0", store).expect("mount"));
    let mut title = Title::new();
    os::register_files(&mut title.registry, vfs).expect("files");
    for library in LIBRARIES {
        // (call, its paths, the errno it fails with or 0)
        for (nid, first, second, errno) in [
            (MKDIR, "/savedata0/one", "", 0),
            (MKDIR, "/savedata0/one", "", 17),
            (MKDIR, "/savedata0/no/one", "", 2),
            (MKDIR, "/app0/one", "", 30),
            (RENAME, "/savedata0/one", "/savedata0/two", 0),
            (RENAME, "/savedata0/one", "/savedata0/two", 2),
            (RENAME, "/savedata0/two", "/app0/two", 30),
            (RMDIR, "/savedata0/one", "", 2),
            (RMDIR, "/savedata0/two", "", 0),
        ] {
            for (address, path) in [(FIRST, first), (SECOND, second)] {
                title.put(address, &[0; 0x80]);
                title.put(address, path.as_bytes());
            }
            title.put(ERRNO, &0x77u32.to_le_bytes());
            let answer = title.call(library, nid, &[FIRST, SECOND]);
            let set = u32::from_le_bytes(title.get(ERRNO));
            let wanted = if errno == 0 {
                (0, 0x77)
            } else {
                (u64::MAX, errno)
            };
            assert_eq!((answer, set), wanted, "{library} {nid} {first}");
        }
        let left = std::fs::read_dir(root.join("save")).expect("read").count();
        assert_eq!(left, 0, "{library}");
        for (nid, arguments) in [(MKDIR, [0, 0]), (RENAME, [FIRST, 0]), (RENAME, [0, FIRST])] {
            assert_eq!(title.call(library, nid, &arguments), u64::MAX);
            assert_eq!(u32::from_le_bytes(title.get(ERRNO)), 14, "a null path");
        }
    }
    std::fs::remove_dir_all(&root).expect("remove");
}

#[test]
fn sleep_counts_seconds_and_none_are_left() {
    let title = Title::new();
    let sleep = |library, seconds| title.call(library, "0wu33hunNdE", &[seconds]);
    for library in LIBRARIES {
        // the upper half of the argument is not part of the count
        assert_eq!((sleep(library, 0), sleep(library, 1 << 32)), (0, 0));
    }
    let start = Instant::now();
    assert_eq!(sleep("libScePosix", 1), 0);
    assert!(start.elapsed() >= Duration::from_secs(1));
}
