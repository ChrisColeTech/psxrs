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

/// A present the host holds: its surface and what runs once it is shown.
pub(crate) type Held = (Option<Surface>, os::Presented);

#[derive(Default)]
pub(crate) struct Recorder {
    pub(crate) registered: Mutex<Vec<Surface>>,
    pub(crate) presented: Mutex<Vec<Option<Surface>>>,
    /// Every submit's buffer pairs, the driver's own word runs, and the frames ended.
    pub(crate) submitted: Mutex<Vec<Vec<(CommandBuffer, CommandBuffer)>>>,
    pub(crate) executed: Mutex<Vec<Vec<u32>>>,
    pub(crate) frames: Mutex<u32>,
    /// What the next submits answer.
    pub(crate) events: Mutex<Vec<GraphicsEvent>>,
    /// The PS5 display buffers something was rendered into, and each flip that showed one.
    #[allow(dead_code)]
    pub(crate) rendered: Mutex<Vec<u64>>,
    #[allow(dead_code)]
    pub(crate) shown_rendered: Mutex<Vec<Surface>>,
    /// Some: presents are held, as a host with its own thread holds them, until the test runs
    /// them (`present_then`).
    #[allow(dead_code)]
    pub(crate) held: Mutex<Option<Vec<Held>>>,
    /// The event sink the GnmDriver attached.
    #[allow(dead_code)]
    pub(crate) sink: Mutex<Option<os::GraphicsEvents>>,
}

impl Recorder {
    /// Runs the held presents in order, as the host's thread would.
    #[allow(dead_code)]
    pub(crate) fn run_held(&self) -> Result<(), RegistryError> {
        let held = self.held.lock().expect("h").as_mut().map(std::mem::take);
        for (surface, then) in held.unwrap_or_default() {
            self.presented.lock().expect("p").push(surface);
            then(Ok(()))?;
        }
        Ok(())
    }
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

    fn attach_events(&self, events: os::GraphicsEvents) {
        *self.sink.lock().expect("k") = Some(events);
    }

    fn present_then(
        &self,
        surface: Option<&Surface>,
        memory: &dyn GuestAccess,
        then: os::Presented,
    ) -> Result<(), RegistryError> {
        if let Some(held) = self.held.lock().expect("h").as_mut() {
            held.push((surface.copied(), then));
            return Ok(());
        }
        then(self.present(surface, memory))
    }

    fn present_rendered(&self, surface: &Surface) -> Result<bool, RegistryError> {
        let rendered = self.rendered.lock().expect("d").contains(&surface.address);
        if rendered {
            self.shown_rendered.lock().expect("sr").push(*surface);
        }
        Ok(rendered)
    }

    fn submit(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        _: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, RegistryError> {
        self.submitted.lock().expect("s").push(buffers.to_vec());
        Ok(self.events.lock().expect("e").clone())
    }

    fn execute(&self, words: &[u32], _: &dyn GuestAccess) -> Result<(), RegistryError> {
        self.executed.lock().expect("x").push(words.to_vec());
        Ok(())
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        *self.frames.lock().expect("f") += 1;
        Ok(())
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
    #[allow(dead_code)]
    pub(crate) video: os::VideoOut,
}

/// Where the fixture's process parameters are; the SDK version is the word at +0x10.
pub(crate) const PROCESS_PARAMETERS: u64 = 0x13c0;

pub(crate) fn fixture() -> Fixture {
    fixture_of(0x400)
}

/// A fixture over `size` bytes of memory, with the GnmDriver family on the same host.
pub(crate) fn fixture_of(size: usize) -> Fixture {
    let mut registry = Registry::default();
    let kernel = os::register_kernel(&mut registry, 0x0001_2000_0000).expect("kernel");
    let memory = fixture_memory(size);
    let host = Arc::new(Recorder::default());
    let access = Arc::new(Shared(Arc::clone(&memory)));
    let video =
        os::register_video_out(&mut registry, &kernel, host.clone(), access).expect("video out");
    let driver = os::register_gnm_driver(&mut registry, &kernel).expect("gnm");
    os::register_gnm_submit(&mut registry, &driver, &video, Some(PROCESS_PARAMETERS))
        .expect("gnm submit");
    Fixture {
        registry,
        memory,
        host,
        video,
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
