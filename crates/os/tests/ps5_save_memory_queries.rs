#![allow(clippy::expect_used)]

//! The PS5 save calls GTA VI adds: save data memory kept in the host's `sce_sdmemory`
//! directory across setups, its parameter and checks; the commit of a created resource; no
//! event and no PS4 save to convert; the directory search under the PS5 library.

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use os::{Registry, SaveFolder, Vfs};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const SAVES5: &str = "libSceSaveData_native";
const INITIALIZE: &str = "TywrFKCoLGY";
const SETUP2: &str = "oQySEUfgXRA";
const GET2: &str = "QwOO7vegnV8";
const SET2: &str = "cduy9v4YmT4";
const COMMIT: &str = "ie7qhZ4X0Cc";
const CREATE: &str = "gjRZNnw0JPE";
const EVENT: &str = "j8xKtiFj0SY";
const CONVERT: &str = "2mfSRGdshtk";
const PROGRESS: &str = "8EA5OMIL1lQ";
const SEARCH: &str = "dyIhnXq-0SM";
const PARAMETER: u64 = 0x809f_0000;
const BUSY: u64 = 0x809f_0003;
const NOT_FOUND: u64 = 0x809f_0008;
const INVALID_USER: u64 = 0x809f_0011;
const NOT_READY: u64 = 0x809f_0012;
const USER: u64 = 0x1000_0000;

struct Title {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
    root: PathBuf,
}

impl Title {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("psxrs-sdmem-{tag}-{}", std::process::id()));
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
        let title = Self {
            registry,
            memory: fixture_memory(0x2000),
            root,
        };
        assert_eq!(title.call(INITIALIZE, vec![0]), 0);
        title
    }
    fn call(&self, nid: &str, arguments: Vec<u64>) -> u64 {
        query(&self.registry, SAVES5, nid, arguments, &self.memory)
    }
    fn put(&self, address: u64, bytes: &[u8]) {
        vec_memory::write(&self.memory, address, bytes).expect("put");
    }
    fn get(&self, address: u64, length: usize) -> Vec<u8> {
        let mut bytes = vec![0; length];
        vec_memory::read(&self.memory, address, &mut bytes).expect("get");
        bytes
    }
    /// A `Setup2` at 0x1000 of `size` bytes for slot 0, keeping a parameter.
    fn setup(&self, user: u64, size: u64) -> u64 {
        self.put(0x1000, &[0; 0x30]);
        self.put(0x1000, &(1 | user << 32).to_le_bytes());
        self.put(0x1008, &size.to_le_bytes());
        self.call(SETUP2, vec![0x1000, 0x1040])
    }
    /// A Get2 or Set2 at 0x1100 for slot 0 with one data record at 0x1200.
    fn transfer(&self, nid: &str, buffer: u64, length: u64, offset: u64) -> u64 {
        self.put(0x1100, &[0; 0x30]);
        self.put(0x1100, &USER.to_le_bytes());
        self.put(0x1108, &0x1200u64.to_le_bytes());
        self.put(0x1120, &if nid == SET2 { 1u64 } else { 0 }.to_le_bytes());
        for (index, value) in [buffer, length, offset].iter().enumerate() {
            self.put(0x1200 + index as u64 * 8, &value.to_le_bytes());
        }
        self.call(nid, vec![0x1100])
    }
}

impl Drop for Title {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn save_data_memory_is_kept_on_the_host_across_setups() {
    let title = Title::new("memory");
    assert_eq!(title.transfer(GET2, 0x1300, 4, 0), NOT_READY);
    assert_eq!(title.setup(0xffff_ffff, 0x100), INVALID_USER);
    assert_eq!(title.setup(USER, 0), PARAMETER);
    assert_eq!(title.setup(USER, 0x100), 0);
    assert_eq!(title.get(0x1040, 8), vec![0; 8], "nothing kept before");
    assert_eq!(title.setup(USER, 0x100), BUSY);
    title.put(0x1300, b"progress");
    assert_eq!(title.transfer(SET2, 0x1300, 8, 0x40), 0);
    assert_eq!(
        title.transfer(SET2, 0x1300, 8, 0xfc),
        PARAMETER,
        "past the end"
    );
    title.put(0x1300, &[0; 8]);
    assert_eq!(title.transfer(GET2, 0x1300, 8, 0x40), 0);
    assert_eq!(title.get(0x1300, 8), b"progress");
    let file = title
        .root
        .join("saves/10000000/PPSA00001/sce_sdmemory/memory.dat");
    let kept = std::fs::read(&file).expect("memory.dat");
    assert_eq!((kept.len(), &kept[0x40..0x48]), (0x100, &b"progress"[..]));
    assert!(file.with_file_name("sce_sys").join("param.sfo").exists());
    // The parameter round-trips: a title set, then read back.
    title.put(0x1400, &[0; 1328]);
    title.put(0x1400, b"GTA VI\0");
    title.put(0x1100, &[0; 0x30]);
    title.put(0x1100, &USER.to_le_bytes());
    title.put(0x1110, &0x1400u64.to_le_bytes());
    assert_eq!(title.call(SET2, vec![0x1100]), 0);
    title.put(0x1400, &[0; 16]);
    assert_eq!(title.call(GET2, vec![0x1100]), 0);
    assert_eq!(&title.get(0x1400, 7), b"GTA VI\0");
}

#[test]
fn commit_events_conversion_and_the_search_name() {
    let title = Title::new("commit");
    let resource = title.call(CREATE, vec![0x1000]);
    title.put(0x1000, &resource.to_le_bytes());
    assert_eq!(title.call(COMMIT, vec![0x1000]), 0);
    assert_eq!(title.call(COMMIT, vec![0]), PARAMETER);
    title.put(0x1000, &(resource | 1 << 32).to_le_bytes());
    let args = support::QueryArgs {
        integers: vec![0x1000],
        memory: Arc::clone(&title.memory),
    };
    let call = os::Call {
        backend: os::Backend::Native,
        thread: 1,
        module: SAVES5,
        nid: COMMIT,
        caller: 0,
        args: &args,
    };
    let error = title.registry.call(call).expect_err("backup");
    assert!(error.to_string().contains("backing up"), "{error}");
    assert_eq!(title.call(EVENT, vec![0, 0x1100]), NOT_FOUND);
    assert_eq!(title.call(EVENT, vec![0, 0]), PARAMETER);
    title.put(0x1100, &USER.to_le_bytes());
    title.put(0x1108, &0x1200u64.to_le_bytes());
    title.put(0x1200, b"SAVE0\0");
    assert_eq!(title.call(CONVERT, vec![0x1100]), NOT_FOUND);
    title.put(0x1200, b"..\0");
    assert_eq!(title.call(CONVERT, vec![0x1100]), PARAMETER);
    title.put(0x1300, &[0xff; 4]);
    assert_eq!(title.call(PROGRESS, vec![0x1300]), 0);
    assert_eq!(title.get(0x1300, 4), vec![0; 4]);
    assert_eq!(
        title.call(SEARCH, vec![0, 0]),
        PARAMETER,
        "registered as PS5"
    );
}
