#![allow(clippy::expect_used)]

//! The PS5 save libraries share the PS4 ones' session and mounts, `sceSaveDataMount3` takes its
//! mode past the system blocks, and `sceSaveDataUmount2` its mount point second.

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use os::{Backend, Call, Registry, SaveFolder, Vfs};
use support::{QueryArgs, fixture_memory, fixture_registry, query, vec_memory};

const SAVES: &str = "libSceSaveData";
const SAVES5: &str = "libSceSaveData_native";
const DIALOG5: &str = "libSceSaveDataDialog.native";
const INITIALIZE: &str = "TywrFKCoLGY";
const TERMINATE: &str = "yKDy8S5yLA0";
const MOUNT3: &str = "ZP4e7rlzOUk";
const UNMOUNT2: &str = "uW4vfTwMQVo";
const MOUNT_INFO: &str = "65VH0Qaaz6s";
const REQUEST: u64 = 0x1000;
const RESULT: u64 = 0x1100;
const NAME: u64 = 0x1200;
const INFO: u64 = 0x1300;
const USER: u64 = 0x1000_0000;
const READ_WRITE_CREATE2: u64 = 0x22;
const PARAMETER: u64 = 0x809f_0000;
const NOT_INITIALIZED: u64 = 0x809f_0001;
const BUSY: u64 = 0x809f_0003;
const NOT_FOUND: u64 = 0x809f_0008;
const DIALOG_NOT_FINISHED: u64 = 0x80b8_0005;

struct Title {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
    root: PathBuf,
}

impl Title {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("psxrs-ps5-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app0 = root.join("app0");
        std::fs::create_dir_all(&app0).expect("app0");
        let vfs = Vfs::new(app0);
        let mut registry = fixture_registry();
        os::register_files(&mut registry, vfs.clone()).expect("files");
        let folder = SaveFolder {
            root: root.join("saves"),
            title_id: "PPSA00001".to_owned(),
        };
        let probe: os::SpaceProbe = Arc::new(|_| Ok(u64::MAX));
        os::register_save_data_with(&mut registry, vfs, folder, probe).expect("saves");
        os::register_ps5(&mut registry, Vec::new()).expect("ps5");
        Self {
            registry,
            memory: fixture_memory(0x800),
            root,
        }
    }

    fn call(&self, library: &str, nid: &str, arguments: Vec<u64>) -> u64 {
        query(&self.registry, library, nid, arguments, &self.memory)
    }

    fn poke(&self, address: u64, value: u64) {
        vec_memory::write(&self.memory, address, &value.to_le_bytes()).expect("poke");
    }

    /// `sceSaveDataMount3` of `SAVE` with `mode`, the system blocks holding another number.
    fn mount(&self, mode: u64) -> u64 {
        vec_memory::write(&self.memory, NAME, b"SAVE\0").expect("name");
        for (index, field) in [USER, NAME, 96, 0x1234_5678, mode, 0].iter().enumerate() {
            self.poke(REQUEST + index as u64 * 8, *field);
        }
        self.call(SAVES5, MOUNT3, vec![REQUEST, RESULT])
    }
}

impl Drop for Title {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_new_mount_and_unmount_share_the_mounts() {
    let title = Title::new("mount3");
    assert_eq!(title.mount(READ_WRITE_CREATE2), NOT_INITIALIZED);
    assert_eq!(title.call(SAVES5, INITIALIZE, vec![0]), 0);
    let null = title.call(SAVES5, MOUNT3, vec![0, RESULT]);
    assert_eq!(null, PARAMETER);
    // Read-write without a create mode: the directory is not there yet. The mode read from the
    // PS4 request's place (the system blocks) would have the create bits set.
    assert_eq!(title.mount(0x2), NOT_FOUND);
    assert_eq!(title.mount(READ_WRITE_CREATE2), 0);
    let mut point = [0; 11];
    vec_memory::read(&title.memory, RESULT, &mut point).expect("mount point");
    assert_eq!(&point, b"/savedata0\0");
    // The PS4 library answers for the same mount.
    assert_eq!(title.call(SAVES, MOUNT_INFO, vec![RESULT, INFO]), 0);
    let mut blocks = [0; 8];
    vec_memory::read(&title.memory, INFO, &mut blocks).expect("blocks");
    assert_eq!(u64::from_le_bytes(blocks), 96);
    unlink_removes_a_file_of_the_mount(&title);
    assert_eq!(title.call(SAVES5, TERMINATE, vec![]), BUSY);
    assert_eq!(title.call(SAVES5, UNMOUNT2, vec![0, 0]), PARAMETER);
    // Mode 1 alone is a plain unmount, as Tetris asks for it (run 36).
    assert_eq!(title.call(SAVES5, UNMOUNT2, vec![1, RESULT]), 0);
    assert_eq!(title.call(SAVES5, UNMOUNT2, vec![0, RESULT]), NOT_FOUND);
    assert_eq!(title.call(SAVES5, TERMINATE, vec![]), 0);
    assert_eq!(title.mount(READ_WRITE_CREATE2), NOT_INITIALIZED);
}

/// `unlink`, on the only kind of mount that takes it.
fn unlink_removes_a_file_of_the_mount(title: &Title) {
    let save = title.root.join("saves/10000000/PPSA00001/SAVE/slot.bin");
    std::fs::write(&save, b"data").expect("save file");
    vec_memory::write(&title.memory, NAME, b"/savedata0/slot.bin\0").expect("path");
    let removed = title.call("libkernel", "VAzswvTOCzI", vec![NAME]);
    assert_eq!(removed, 0);
    assert!(!save.exists());
}

/// A backup (0x10000, also with 1), and any other bit, which the references disagree on.
#[test]
fn an_unmount_that_backs_up_or_has_another_bit_fails_by_name() {
    let title = Title::new("umount2");
    for (mode, reason) in [
        (0x1_0000, "backing up"),
        (0x1_0001, "backing up"),
        (0x2, "the references disagree"),
    ] {
        let args = QueryArgs {
            integers: vec![mode, RESULT],
            memory: Arc::clone(&title.memory),
        };
        let error = title
            .registry
            .call(Call {
                backend: Backend::Native,
                thread: 1,
                module: SAVES5,
                nid: UNMOUNT2,
                caller: 0x4000,
                args: &args,
            })
            .expect_err("refused");
        let error = error.to_string();
        assert!(
            error.contains("sceSaveDataUmount2") && error.contains(reason),
            "{error}"
        );
    }
}

#[test]
fn the_dialog_library_is_the_ps4_one() {
    let title = Title::new("dialog");
    assert_eq!(title.call(DIALOG5, "KK3Bdg1RWK0", vec![]), 0);
    let result = title.call(DIALOG5, "yEiJ-qqr6Cg", vec![RESULT]);
    assert_eq!(result, DIALOG_NOT_FINISHED);
    for nid in ["s9e3+YpRnzw", "YuH2FA7azqQ", "4tPhsP6FpDI"] {
        assert!(title.registry.contains(DIALOG5, nid), "{nid}");
    }
}
