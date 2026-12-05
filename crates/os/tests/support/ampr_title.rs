//! A title with `/app0` holding `pack/a.rpf` ("0123456789") and a directory `pack/dir`, APR
//! registered over it, and 64 KiB of guest memory at 0x1000 that the APR engine reaches too.

use std::sync::{Arc, Mutex};

use os::{GuestAccess, GuestMapper, RegistryError};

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

/// The maps, unmaps and protections the AMM engine asked for: (what, address, size, bits).
#[derive(Default)]
pub(crate) struct Mapped(pub(crate) Mutex<Vec<(&'static str, u64, u64, u32)>>);

impl Mapped {
    fn note(&self, call: (&'static str, u64, u64, u32)) -> Result<(), RegistryError> {
        self.0.lock().expect("mapped").push(call);
        Ok(())
    }
}

impl GuestMapper for Mapped {
    fn map(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        self.note(("map", address, size, protection))
    }

    fn unmap(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.note(("unmap", address, size, 0))
    }

    fn protect(&self, address: u64, size: u64, protection: u32) -> Result<(), RegistryError> {
        self.note(("protect", address, size, protection))
    }
}

pub(crate) fn title(test: &str) -> Title {
    title_mapped(test).0
}

fn root(test: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("psxrs-apr-{test}-{}", std::process::id()))
}

/// The host folder of the title's `/temp0`.
#[allow(dead_code)]
pub(crate) fn temporary_root(test: &str) -> std::path::PathBuf {
    root(test).join("temp0")
}

/// The host folder of the title's `/download0`; `/app0` (its `sce_sys`) is the parent.
#[allow(dead_code)]
pub(crate) fn download_root(test: &str) -> std::path::PathBuf {
    root(test).join("download0")
}

/// The title, and what its AMM engine mapped.
pub(crate) fn title_mapped(test: &str) -> (Title, Arc<Mapped>) {
    let root = root(test);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("pack/dir")).expect("app0");
    std::fs::write(root.join("pack/a.rpf"), b"0123456789").expect("file");
    let mut title = Title::new();
    title.memory.lock().expect("memory").resize(0x1_0000, 0);
    let memory = Arc::new(Memory(Arc::clone(&title.memory)));
    let mapped = Arc::new(Mapped::default());
    let vfs = os::Vfs::new(root.clone());
    // The temporary data, served from `<root>/temp0` (`temporary_root`).
    std::fs::create_dir_all(root.join("temp0")).expect("temp0");
    let temp = Arc::new(os::HostStore::new(root.join("temp0")));
    assert!(vfs.add_mount("/temp0", temp).expect("mount"));
    // The download data, served from `<root>/download0` (`download_root`).
    std::fs::create_dir_all(root.join("download0")).expect("download0");
    let download = Arc::new(os::HostStore::new(root.join("download0")));
    assert!(vfs.add_mount("/download0", download).expect("mount"));
    os::register_files(&mut title.registry, vfs.clone()).expect("files");
    let mapper: Arc<dyn GuestMapper> = mapped.clone();
    os::register_ampr(&mut title.registry, vfs, memory, mapper).expect("ampr");
    (title, mapped)
}
