//! A synthetic PS5 title on the real device: the AGC submit call, the gfx10 queue, the
//! VideoOut port and `gpu::Host`, without a window. Its three display buffers are 128 x 128.
#![allow(dead_code)]

#[path = "../../../os/tests/support/mod.rs"]
pub mod support;

use std::sync::{Arc, Mutex};

use gpu::{Gfx10Queue, Host, HostOptions};
use os::{Args, Backend, Call, GuestAccess, Registry, RegistryError, Value};
use support::{fixture_memory, query, vec_memory};

use crate::words;

pub const SIDE: u32 = 128;
/// Display buffer 0. Each buffer is one 64 KiB block.
pub const DISPLAY: u64 = 0x1_0000;
pub const LABEL: u64 = 0x3000;
/// Free for targets and their like, in whole blocks.
pub const FREE: u64 = 0x4_0000;
pub const RECTANGLE: u64 = 0x5000;
pub const SOLID: u64 = 0x5400;
pub const ATTRIBUTE: u64 = 0x5800;
const ATTRIBUTE_BLOCK: u64 = 0x1400;
const BUFFERS: u64 = 0x1460;
const DESCRIPTION: u64 = 0x1500;
const PACKETS: u64 = 0x8000;
/// Where the shared tests' memory starts.
const MEMORY_START: u64 = 0x1000;
const MEMORY: usize = 0x80_0000;

/// A guest CPU write in the middle of a submit: after this many reads that start at the
/// address, the bytes are written there, before the next such read.
type Trap = Arc<Mutex<Option<(u64, usize, Vec<u8>)>>>;

struct Shared(Arc<Mutex<Vec<u8>>>, Trap);

impl GuestAccess for Shared {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let mut trap = self.1.lock().expect("the trap");
        if let Some((at, reads, written)) = &mut *trap
            && *at == address
        {
            match reads {
                0 => {
                    vec_memory::write(&self.0, address, written)?;
                    *trap = None;
                }
                _ => *reads -= 1,
            }
        }
        drop(trap);
        vec_memory::read(&self.0, address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.0, address, bytes)
    }
}

struct Guest(Vec<u64>, Arc<Mutex<Vec<u8>>>);

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        (index < 6).then(|| self.0.get(index).copied())?
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.0.get(index + 6).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.1, address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.1, address, bytes)
    }
}

pub struct Title {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
    trap: Trap,
    pub host: Arc<Host>,
    pub queue: Arc<Gfx10Queue>,
}

impl Title {
    /// `None` unless the opt-in GPU runs are on.
    pub fn new() -> Option<Self> {
        Self::with_access(|memory| memory)
    }

    /// A test may observe or track accesses without replacing the real queue or renderer.
    pub fn with_access(
        wrap: impl FnOnce(Arc<dyn GuestAccess>) -> Arc<dyn GuestAccess>,
    ) -> Option<Self> {
        if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
            println!("skipped: set PSXRS_VULKAN=1");
            return None;
        }
        let host = Arc::new(Host::create(HostOptions::default()).expect("a host"));
        println!("{}", host.describe().expect("a device"));
        let mut registry = Registry::default();
        let memory = fixture_memory(MEMORY);
        let trap = Trap::default();
        let access = wrap(Arc::new(Shared(Arc::clone(&memory), Arc::clone(&trap))));
        let kernel = os::register_kernel(&mut registry, 0x1_2000_0000).expect("kernel");
        let video = os::register_video_out(&mut registry, &kernel, host.clone(), access);
        let video = video.expect("video out");
        let queue = Arc::new(Gfx10Queue::drawing(host.clone()));
        os::register_agc_submit(&mut registry, &video, queue.clone()).expect("submit");
        let title = Self {
            registry,
            memory,
            trap,
            host,
            queue,
        };
        let video = "libSceVideoOut";
        // This call maps a page, which the shared tests' arguments can do.
        let (registry, memory) = (&title.registry, &title.memory);
        let open = query(registry, video, "Up36PTk687E", vec![0xff, 0, 0, 0], memory);
        assert_eq!(open, 1);
        let format = 0x8000_0000_0000_0000;
        let (block, side) = (ATTRIBUTE_BLOCK, u64::from(SIDE));
        let set = [block, format, 0, side, side, 0, 0, 0];
        assert_eq!(title.call(video, "PjS5uASwcV8", &set), Ok(0));
        for index in 0..3 {
            let buffer = [DISPLAY + index * 0x1_0000, 0, 0, 0];
            let bytes: Vec<u8> = buffer.iter().flat_map(|word| word.to_le_bytes()).collect();
            title.put(BUFFERS + index * 32, &bytes);
        }
        let register = [1, 0, 0, BUFFERS, 3, block, 0, 0];
        assert_eq!(title.call(video, "rKBUtgRrtbk", &register), Ok(0));
        title.put(RECTANGLE, &words::program(&words::RECTANGLE, 1));
        title.put(SOLID, &words::program(&words::SOLID, 2));
        title.put(ATTRIBUTE, &words::program(&words::ATTRIBUTE, 3));
        Some(title)
    }

    fn call(&self, module: &str, nid: &str, arguments: &[u64]) -> Result<u64, RegistryError> {
        let args = Guest(arguments.to_vec(), Arc::clone(&self.memory));
        let call = Call {
            backend: Backend::Lift,
            thread: 1,
            module,
            nid,
            caller: 0x4000,
            args: &args,
        };
        match self.registry.call(call)? {
            Value::Integer(value) => Ok(value),
            Value::Float(_) => unreachable!("an integer result"),
        }
    }

    /// The first address past the title's memory. Mapping more moves it.
    pub fn memory_end(&self) -> u64 {
        MEMORY_START + self.memory.lock().expect("memory").len() as u64
    }

    pub fn put(&self, address: u64, bytes: &[u8]) {
        vec_memory::write(&self.memory, address, bytes).expect("put");
    }

    /// As a guest CPU thread would, during the next submit: after `reads` reads by the queue
    /// that start at `address`, writes `bytes` there before the next one.
    pub fn write_after_reads(&self, address: u64, reads: usize, bytes: Vec<u8>) {
        *self.trap.lock().expect("the trap") = Some((address, reads, bytes));
    }

    pub fn get(&self, address: u64, bytes: usize) -> Vec<u8> {
        let mut found = vec![0; bytes];
        vec_memory::read(&self.memory, address, &mut found).expect("get");
        found
    }

    /// Submits these packets as one buffer, as the title would.
    pub fn submit(&self, packets: &[Vec<u32>]) -> Result<u64, RegistryError> {
        let all = packets.concat();
        let bytes: Vec<u8> = all.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.put(PACKETS, &bytes);
        self.put(DESCRIPTION, &PACKETS.to_le_bytes());
        self.put(DESCRIPTION + 8, &(all.len() as u32).to_le_bytes());
        self.call("libSceAgcDriver", "UglJIZjGssM", &[DESCRIPTION])
    }

    /// The frame last shown: each texel's red, green, blue and alpha.
    pub fn frame(&self) -> Vec<[u8; 4]> {
        let (width, height, bytes) = self.host.last_frame().expect("a frame");
        assert_eq!((width, height), (SIDE, SIDE));
        let texels = bytes.as_chunks::<4>().0.iter();
        texels.map(|[b, g, r, a]| [*r, *g, *b, *a]).collect()
    }
}

/// A flip of buffer 0, then a release of 2 to the label.
pub fn flip() -> Vec<u32> {
    let mut flip = words::packet(0x10, &[1, 0, 1, 7, 0]);
    flip[0] |= 0x17 << 2;
    let label = LABEL as u32;
    let release = words::packet(0x49, &[0x514, 0x4000_0000, label, 0, 2, 0, 0]);
    [flip, release].concat()
}

/// Binds a pixel program that exports this colour.
pub fn solid(color: [f32; 4]) -> Vec<u32> {
    words::pixel(SOLID, 2, 4, &color.map(f32::to_bits))
}

/// Binds the vertex program for a rectangle at this depth. `x` is its third vertex's.
pub fn rectangle(x: f32, z: f32) -> Vec<u32> {
    words::vertex(RECTANGLE, 1, &[x.to_bits(), z.to_bits()])
}

/// Colour target 0 is display buffer 0.
pub fn display() -> Vec<u32> {
    words::color(DISPLAY, (SIDE, SIDE), 27, 1)
}
