#![allow(clippy::expect_used)]

//! The PS5 transaction resources, `sceSaveDataPrepare` and `sceSaveDataSaveIconByPath`, through
//! `libSceSaveData_native`: what they do, their errors, calls in the wrong order, and that what
//! they write stays below the run's own save folder.

mod support;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use os::{Backend, Call, Registry, SaveFolder, Vfs};
use support::{QueryArgs, fixture_memory, fixture_registry, query, vec_memory};

const SAVES5: &str = "libSceSaveData_native";
const INITIALIZE: &str = "TywrFKCoLGY";
const MOUNT3: &str = "ZP4e7rlzOUk";
const UNMOUNT2: &str = "uW4vfTwMQVo";
const CREATE: &str = "gjRZNnw0JPE";
const DELETE: &str = "lJUQuaKqoKY";
const PREPARE: &str = "sDCBrmc61XU";
const ICON: &str = "Z7z6HXWORJY";
const REQUEST: u64 = 0x1000;
const RESULT: u64 = 0x1100;
const NAME: u64 = 0x1200;
const PARAM: u64 = 0x1300;
const PATH: u64 = 0x1400;
const OTHER_POINT: u64 = 0x1500;
const USER: u64 = 0x1000_0000;
const READ_ONLY: u64 = 0x1;
const READ_WRITE_CREATE2: u64 = 0x22;
const PARAMETER: u64 = 0x809f_0000;
const NOT_INITIALIZED: u64 = 0x809f_0001;

struct Title {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
    root: PathBuf,
}

impl Title {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("psxrs-ps5tx-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app0 = root.join("app0");
        std::fs::create_dir_all(app0.join("sce_sys")).expect("app0");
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

    fn call(&self, nid: &str, arguments: Vec<u64>) -> u64 {
        query(&self.registry, SAVES5, nid, arguments, &self.memory)
    }

    /// The call stops the run, with its name in the reason.
    fn stops(&self, nid: &str, name: &str, integers: Vec<u64>) -> String {
        let args = QueryArgs {
            integers,
            memory: Arc::clone(&self.memory),
        };
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module: SAVES5,
            nid,
            caller: 0x4000,
            args: &args,
        };
        let error = self.registry.call(call).expect_err("a stop").to_string();
        assert!(error.contains(name), "{error}");
        error
    }

    fn write(&self, address: u64, bytes: &[u8]) {
        vec_memory::write(&self.memory, address, bytes).expect("write");
    }

    /// `sceSaveDataMount3` of `SAVE` with `mode`, at `/savedata0`.
    fn mount(&self, mode: u64) -> u64 {
        self.write(NAME, b"SAVE\0");
        for (index, field) in [USER, NAME, 96, 0, mode, 0].iter().enumerate() {
            self.write(REQUEST + index as u64 * 8, &field.to_le_bytes());
        }
        self.call(MOUNT3, vec![REQUEST, RESULT])
    }

    fn prepare(&self, resource: u64) -> u64 {
        self.write(PARAM, &(resource as u32).to_le_bytes());
        self.write(PARAM + 4, &1u32.to_le_bytes());
        self.call(PREPARE, vec![RESULT, PARAM])
    }

    fn save(&self) -> PathBuf {
        self.root.join("saves/10000000/PPSA00001/SAVE")
    }
}

impl Drop for Title {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Every file below `path`.
fn files(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let each = entries.flatten().map(|entry| entry.path());
    each.flat_map(|path| match path.is_dir() {
        true => files(&path),
        false => vec![path],
    })
    .collect()
}

#[test]
fn a_resource_has_a_number_from_1_until_it_is_deleted() {
    let title = Title::new("resources");
    assert_eq!(title.call(CREATE, vec![0x1000]), NOT_INITIALIZED);
    assert_eq!(title.call(INITIALIZE, vec![0]), 0);
    assert_eq!(title.call(CREATE, vec![0x1000]), 1);
    assert_eq!(title.call(CREATE, vec![0]), 2);
    assert_eq!(title.call(DELETE, vec![1]), 0);
    let name = "sceSaveDataDeleteTransactionResource";
    let again = title.stops(DELETE, name, vec![1]);
    assert!(again.contains("resource 1"), "{again}");
    title.stops(DELETE, name, vec![7]);
    // A number is never given out twice.
    assert_eq!(title.call(CREATE, vec![0]), 3);
    assert_eq!(title.call(DELETE, vec![2]), 0);
    assert_eq!(title.call(DELETE, vec![3]), 0);
}

#[test]
fn prepare_needs_a_live_resource_and_a_mount() {
    let title = Title::new("prepare");
    assert_eq!(title.prepare(1), NOT_INITIALIZED);
    assert_eq!(title.call(INITIALIZE, vec![0]), 0);
    let name = "sceSaveDataPrepare";
    // Nothing mounted yet, and then no such resource.
    assert_eq!(title.call(CREATE, vec![0]), 1);
    title.write(RESULT, b"/savedata0\0");
    title.stops(PREPARE, name, vec![RESULT, PARAM]);
    assert_eq!(title.mount(READ_WRITE_CREATE2), 0);
    assert_eq!(title.prepare(1), 0);
    title.write(PARAM, &5u32.to_le_bytes());
    assert!(
        title
            .stops(PREPARE, name, vec![RESULT, PARAM])
            .contains("resource 5")
    );
    title.write(OTHER_POINT, b"/savedata9\0");
    title.write(PARAM, &1u32.to_le_bytes());
    title.stops(PREPARE, name, vec![OTHER_POINT, PARAM]);
    for nulls in [vec![0, PARAM], vec![RESULT, 0]] {
        title.stops(PREPARE, name, nulls);
    }
    // After it is deleted, it can't be used.
    assert_eq!(title.call(DELETE, vec![1]), 0);
    assert!(
        title
            .stops(PREPARE, name, vec![RESULT, PARAM])
            .contains("resource 1")
    );
}

#[test]
fn an_icon_by_path_is_copied_into_the_mounted_directory_only() {
    let title = Title::new("icon");
    let picture = b"\x89PNG icon bytes".to_vec();
    std::fs::write(title.root.join("app0/sce_sys/pic.png"), &picture).expect("picture");
    title.write(PATH, b"/app0/sce_sys/pic.png\0");
    assert_eq!(title.call(ICON, vec![RESULT, PATH]), NOT_INITIALIZED);
    assert_eq!(title.call(INITIALIZE, vec![0]), 0);
    let name = "sceSaveDataSaveIconByPath";
    title.write(RESULT, b"/savedata0\0");
    title.stops(ICON, name, vec![RESULT, PATH]);
    assert_eq!(title.mount(READ_WRITE_CREATE2), 0);
    let before = files(&title.root);
    assert_eq!(title.call(ICON, vec![0, PATH]), PARAMETER);
    assert_eq!(title.call(ICON, vec![RESULT, 0]), PARAMETER);
    assert_eq!(title.call(ICON, vec![RESULT, PATH]), 0);
    let icon = title.save().join("sce_sys/icon0.png");
    assert_eq!(std::fs::read(&icon).expect("icon"), picture);
    // The only new file is the icon, below the run's own save folder.
    let new: Vec<PathBuf> = files(&title.root)
        .into_iter()
        .filter(|path| !before.contains(path))
        .collect();
    assert!(new.is_empty() || new == [icon.clone()], "{new:?}");
    assert!(icon.starts_with(title.root.join("saves")));
    title.write(PATH, b"/app0/sce_sys/none.png\0");
    assert!(
        title
            .stops(ICON, name, vec![RESULT, PATH])
            .contains("none.png")
    );
    // A read-only mount gets its icon too, as Tetris needs (run 35), and its files stay as
    // they are.
    assert_eq!(title.call(UNMOUNT2, vec![0, RESULT]), 0);
    assert_eq!(title.mount(READ_ONLY), 0);
    title.write(PATH, b"/app0/sce_sys/pic.png\0");
    std::fs::remove_file(&icon).expect("old icon");
    let before = files(&title.root);
    assert_eq!(title.call(ICON, vec![RESULT, PATH]), 0);
    assert_eq!(std::fs::read(&icon).expect("icon"), picture);
    let after = files(&title.root);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
}
