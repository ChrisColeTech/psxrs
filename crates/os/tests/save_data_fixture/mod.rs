//! A registry with the file calls and the save family over a temporary host folder, and a
//! guest memory the tests lay requests out in.
#![allow(clippy::expect_used)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use os::{Registry, SaveFolder, Vfs};

use crate::support::{self, fixture_memory, query};

pub(crate) const SAVE: &str = "libSceSaveData";
pub(crate) const KERNEL: &str = "libkernel";
pub(crate) const BASE: u64 = 0x1000;
pub(crate) const REQUEST: u64 = BASE;
pub(crate) const RESULT: u64 = BASE + 0x100;
pub(crate) const NAME: u64 = BASE + 0x200;
pub(crate) const PATH: u64 = BASE + 0x300;
pub(crate) const DATA: u64 = BASE + 0x400;
pub(crate) const PARAM: u64 = BASE + 0x1000;
pub(crate) const USER: u64 = 0x1000_0000;
pub(crate) const RDWR_CREATE2: u64 = 0x22;

pub(crate) struct Fixture {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
    pub root: PathBuf,
}

impl Fixture {
    pub fn new(tag: &str) -> Self {
        Self::with_free_bytes(tag, u64::MAX)
    }

    /// The same, on a host volume with `free` bytes left.
    pub fn with_free_bytes(tag: &str, free: u64) -> Self {
        let root = std::env::temp_dir().join(format!("psxrs-save-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app0 = root.join("app0");
        std::fs::create_dir_all(&app0).expect("app0");
        let vfs = Vfs::new(app0);
        let mut registry = support::fixture_registry();
        os::register_files(&mut registry, vfs.clone()).expect("files");
        let folder = SaveFolder {
            root: root.join("saves"),
            title_id: "CUSA00001".to_owned(),
        };
        let probe: os::SpaceProbe = Arc::new(move |_| Ok(free));
        os::register_save_data_with(&mut registry, vfs, folder, probe).expect("saves");
        Self {
            registry,
            memory: fixture_memory(0x4000),
            root,
        }
    }

    pub fn call(&self, library: &str, nid: &str, arguments: Vec<u64>) -> u64 {
        query(&self.registry, library, nid, arguments, &self.memory)
    }

    pub fn poke(&self, address: u64, bytes: &[u8]) {
        let at = (address - BASE) as usize;
        self.memory.lock().expect("memory")[at..at + bytes.len()].copy_from_slice(bytes);
    }

    pub fn peek(&self, address: u64, length: usize) -> Vec<u8> {
        let at = (address - BASE) as usize;
        self.memory.lock().expect("memory")[at..at + length].to_vec()
    }

    pub fn text(&self, address: u64, text: &str) {
        self.poke(address, text.as_bytes());
        self.poke(address + text.len() as u64, &[0]);
    }

    /// `sceSaveDataMount2` of `directory` with `mode`; the code.
    pub fn mount(&self, directory: &str, mode: u64) -> u64 {
        self.text(NAME, directory);
        self.poke(REQUEST, &USER.to_le_bytes());
        self.poke(REQUEST + 8, &NAME.to_le_bytes());
        self.poke(REQUEST + 16, &96u64.to_le_bytes());
        self.poke(REQUEST + 24, &mode.to_le_bytes());
        self.call(SAVE, "0z45PIH+SNI", vec![REQUEST, RESULT])
    }

    pub fn open(&self, path: &str, flags: u64) -> u64 {
        self.text(PATH, path);
        self.call(KERNEL, "1G3lF1Gg1k8", vec![PATH, flags, 0o666])
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
