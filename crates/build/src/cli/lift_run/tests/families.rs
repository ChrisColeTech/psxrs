use std::path::{Path, PathBuf};
use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

use super::{mount_storage, save_root};

const MKDIR: &str = "JGMio+21L4c";
const RENAME: &str = "NN01qLRhiqU";
const FIRST: u64 = 0x1000;
const SECOND: u64 = 0x1400;

struct Paths<'a>(&'a Mutex<Vec<u8>>);

impl Args for Paths<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        [FIRST, SECOND].get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        let start = (address - FIRST) as usize;
        let memory = self.0.lock().expect("memory");
        out.copy_from_slice(&memory[start..start + out.len()]);
        Ok(())
    }
}

fn call(registry: &Registry, nid: &str, first: &str, second: &str) -> Value {
    let mut memory = vec![0; 0x800];
    for (at, path) in [(0, first), (0x400, second)] {
        memory[at..at + path.len()].copy_from_slice(path.as_bytes());
    }
    let memory = Mutex::new(memory);
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libScePosix",
        nid,
        caller: 0x4000,
        args: &Paths(&memory),
    };
    registry.call(call).expect("the call")
}

/// Every folder below one, and what they hold.
fn below(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(next) = waiting.pop() {
        for entry in std::fs::read_dir(next).expect("read") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                waiting.push(path.clone());
            }
            found.push(path.strip_prefix(folder).expect("below").to_path_buf());
        }
    }
    found.sort();
    found
}

/// The titles' `/data`, `/temp` and `/temp0` in a test run are below its folder, whichever call
/// changes them, and so are its saves. The dump beside it stays as it was.
#[test]
fn a_test_runs_mounts_and_saves_are_below_its_own_folder() {
    let root = std::env::temp_dir().join(format!("psxrs-families-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (dump, own) = (root.join("dump"), root.join("run"));
    std::fs::create_dir_all(dump.join("kept")).expect("dump");
    std::fs::create_dir_all(&own).expect("run");
    let vfs = os::Vfs::new(dump.clone());
    mount_storage(&vfs, "CUSA00000", Some(&own)).expect("mounts");
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 1 << 32).expect("startup");
    os::register_files(&mut registry, vfs).expect("files");
    for point in ["/data", "/temp"] {
        let (made, moved) = (format!("{point}/made"), format!("{point}/moved"));
        assert_eq!(call(&registry, MKDIR, &made, ""), Value::Integer(0));
        let renamed = call(&registry, RENAME, &made, &moved);
        assert_eq!(renamed, Value::Integer(0));
    }
    let made = call(&registry, MKDIR, "/temp0/other", "");
    assert_eq!(made, Value::Integer(0));
    let made = call(&registry, MKDIR, "/download0/settings", "");
    assert_eq!(made, Value::Integer(0));
    let mut wanted = Vec::new();
    let folders = [
        ("data", &["moved"][..]),
        ("temp", &["moved", "other"]),
        ("download", &["settings"]),
    ];
    for (folder, inside) in folders {
        let title = Path::new(folder).join("CUSA00000");
        wanted.extend([PathBuf::from(folder), title.clone()]);
        wanted.extend(inside.iter().map(|name| title.join(name)));
    }
    wanted.sort();
    assert_eq!(below(&own), wanted);
    assert_eq!(below(&dump), [PathBuf::from("kept")]);
    let saves = save_root(Some(&own)).expect("saves");
    assert_eq!(saves, own.join("savedata"));
    std::fs::remove_dir_all(&root).expect("remove");
}
