//! A title with `/app0` holding `pack/a.rpf` ("0123456789") and a directory `pack/dir`, APR
//! registered over it, and 64 KiB of guest memory at 0x1000 that the APR engine reaches too.

use std::sync::{Arc, Mutex};

use os::{GuestAccess, RegistryError};

#[path = "title.rs"]
pub(crate) mod title;

pub(crate) use title::Title;
use title::vec_memory;

struct Memory(Arc<Mutex<Vec<u8>>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.0, address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.0, address, bytes)
    }
}

pub(crate) fn title(test: &str) -> Title {
    let root = std::env::temp_dir().join(format!("psxrs-apr-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("pack/dir")).expect("app0");
    std::fs::write(root.join("pack/a.rpf"), b"0123456789").expect("file");
    let mut title = Title::new();
    title.memory.lock().expect("memory").resize(0x1_0000, 0);
    let memory = Arc::new(Memory(Arc::clone(&title.memory)));
    let vfs = os::Vfs::new(root);
    os::register_files(&mut title.registry, vfs.clone()).expect("files");
    os::register_ampr(&mut title.registry, vfs, memory).expect("ampr");
    title
}
