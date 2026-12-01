#![allow(clippy::expect_used)]

//! A registry with the kernel and VideoOut over the shared test memory, a GPU that records what
//! it is asked to do, and the calls the VideoOut tests make.

use std::sync::{Arc, Mutex};

use os::{
    CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess, Registry, RegistryError, Surface,
};

use crate::support::{fixture_memory, query, vec_memory};

const VIDEO: &str = "libSceVideoOut";
const KERNEL: &str = "libkernel";

#[derive(Default)]
pub(crate) struct Recorder {
    pub(crate) registered: Mutex<Vec<Surface>>,
    pub(crate) presented: Mutex<Vec<Option<Surface>>>,
}

impl GraphicsHost for Recorder {
    fn register_surface(&self, surface: &Surface) -> Result<(), RegistryError> {
        self.registered.lock().expect("r").push(*surface);
        Ok(())
    }

    fn present(&self, surface: Option<&Surface>, _: &dyn GuestAccess) -> Result<(), RegistryError> {
        self.presented.lock().expect("p").push(surface.copied());
        Ok(())
    }

    fn submit(
        &self,
        _: &[(CommandBuffer, CommandBuffer)],
        _: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        Ok(Vec::new())
    }
}

struct Shared(Arc<Mutex<Vec<u8>>>);

impl GuestAccess for Shared {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.0, address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.0, address, bytes)
    }
}

pub(crate) struct Fixture {
    pub(crate) registry: Registry,
    pub(crate) memory: Arc<Mutex<Vec<u8>>>,
    pub(crate) host: Arc<Recorder>,
}

pub(crate) fn fixture() -> Fixture {
    let mut registry = Registry::default();
    let kernel = os::register_kernel(&mut registry, 0x0001_2000_0000).expect("kernel");
    let memory = fixture_memory(0x400);
    let host = Arc::new(Recorder::default());
    let access = Arc::new(Shared(Arc::clone(&memory)));
    os::register_video_out(&mut registry, &kernel, host.clone(), access).expect("video out");
    Fixture {
        registry,
        memory,
        host,
    }
}

impl Fixture {
    pub(crate) fn video(&self, nid: &str, args: Vec<u64>) -> u64 {
        query(&self.registry, VIDEO, nid, args, &self.memory)
    }

    pub(crate) fn kernel(&self, nid: &str, args: Vec<u64>) -> u64 {
        query(&self.registry, KERNEL, nid, args, &self.memory)
    }

    pub(crate) fn word(&self, address: u64) -> u64 {
        let mut bytes = [0u8; 8];
        vec_memory::read(&self.memory, address, &mut bytes).expect("word");
        u64::from_le_bytes(bytes)
    }

    /// A 40-byte attribute at 0x1100 and two buffer addresses at 0x1200.
    pub(crate) fn attribute(&self, width: u32, pitch: u32, tiling: u32) {
        let fields = [0x8000_0000u32, tiling, 0, width, 720, pitch, 0, 0, 0, 0];
        for (index, field) in fields.iter().enumerate() {
            let at = 0x1100 + index as u64 * 4;
            vec_memory::write(&self.memory, at, &field.to_le_bytes()).expect("attribute");
        }
        for (index, address) in [0x10_0000u64, 0x20_0000].iter().enumerate() {
            let at = 0x1200 + index as u64 * 8;
            vec_memory::write(&self.memory, at, &address.to_le_bytes()).expect("address");
        }
    }
}
