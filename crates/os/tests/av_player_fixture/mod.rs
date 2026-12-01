//! A registry with `libSceAvPlayer` over a scripted decoder, a guest memory, and a "title":
//! guest functions (allocators, a file reader, an event handler) served by the test, with a
//! log of every call the library makes into them.
#![allow(clippy::expect_used, clippy::panic)]

pub(crate) mod script;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

use crate::support::vec_memory;

pub(crate) const LIBRARY: &str = "libSceAvPlayer";
pub(crate) const BASE: u64 = 0x1000;
pub(crate) const INIT: u64 = BASE;
pub(crate) const NAME: u64 = BASE + 0x100;
pub(crate) const OUT: u64 = BASE + 0x200;
/// Where a test leaves its handle for the event handler's call back into the library.
pub(crate) const HANDLE: u64 = BASE + 0x300;
pub(crate) const HEAP: u64 = BASE + 0x1000;
/// Room for two padded 1920 x 1080 pictures.
const MEMORY: usize = 0x80_0000;
pub(crate) const OBJECT: u64 = 0x7700;
/// Guest function addresses: allocate, deallocate, the texture pair, the file four, events.
const CALLS: [u64; 9] = [
    0x9001, 0x9002, 0x9003, 0x9004, 0x9011, 0x9012, 0x9013, 0x9014, 0x9021,
];

pub(crate) struct Fixture {
    pub registry: Registry,
    pub memory: Arc<Mutex<Vec<u8>>>,
    pub clock: Arc<AtomicU64>,
    /// Every call into the title: `name arguments`.
    pub log: Mutex<Vec<String>>,
    /// The file the title's reader serves.
    pub file: Vec<u8>,
    heap: AtomicU64,
}

impl Fixture {
    pub fn new(
        script: Arc<dyn os::MediaHost>,
        app0: std::path::PathBuf,
        file: Vec<u8>,
    ) -> Arc<Self> {
        let mut registry = Registry::default();
        let clock = Arc::new(AtomicU64::new(0));
        let time = Arc::clone(&clock);
        let vfs = os::Vfs::new(app0);
        let now: os::MovieClock = Arc::new(move || time.load(Ordering::SeqCst));
        os::register_av_player_with(&mut registry, vfs, script, now).expect("register");
        Arc::new(Self {
            registry,
            memory: Arc::new(Mutex::new(vec![0; MEMORY])),
            clock,
            log: Mutex::new(Vec::new()),
            file,
            heap: AtomicU64::new(HEAP),
        })
    }

    pub fn try_call(self: &Arc<Self>, nid: &str, integers: Vec<u64>) -> Result<u64, RegistryError> {
        let args = Title {
            fixture: Arc::clone(self),
            integers,
        };
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module: LIBRARY,
            nid,
            caller: 0,
            args: &args,
        };
        self.registry.call(call).map(|value| match value {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        })
    }

    pub fn call(self: &Arc<Self>, nid: &str, integers: Vec<u64>) -> u64 {
        self.try_call(nid, integers).expect("call")
    }

    pub fn poke(&self, address: u64, bytes: &[u8]) {
        vec_memory::write(&self.memory, address, bytes).expect("poke");
    }

    pub fn peek(&self, address: u64, length: usize) -> Vec<u8> {
        let mut bytes = vec![0; length];
        vec_memory::read(&self.memory, address, &mut bytes).expect("peek");
        bytes
    }

    pub fn word(&self, address: u64) -> u64 {
        u64::from_le_bytes(self.peek(address, 8).try_into().expect("u64"))
    }

    pub fn half(&self, address: u64) -> u32 {
        u32::from_le_bytes(self.peek(address, 4).try_into().expect("u32"))
    }

    pub fn set_clock(&self, milliseconds: u64) {
        self.clock.store(milliseconds, Ordering::SeqCst);
    }

    /// The log since the last take.
    pub fn taken(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().expect("log"))
    }

    /// Writes init data with the allocators, and the file and event functions asked for,
    /// then `sceAvPlayerInit`; the handle, also left at `HANDLE`.
    pub fn init(self: &Arc<Self>, files: bool, events: bool, buffers: i32) -> u64 {
        let mut words = [
            OBJECT, CALLS[0], CALLS[1], CALLS[2], CALLS[3], 0, 0, 0, 0, 0, 0, 0,
        ];
        if files {
            words[5..10].copy_from_slice(&[OBJECT + 1, CALLS[4], CALLS[5], CALLS[6], CALLS[7]]);
        }
        if events {
            words[10..12].copy_from_slice(&[OBJECT + 2, CALLS[8]]);
        }
        let mut data: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        data.resize(120, 0);
        data[104..108].copy_from_slice(&buffers.to_le_bytes());
        self.poke(INIT, &data);
        let handle = self.call("aS66RI0gGgo", vec![INIT]);
        self.poke(HANDLE, &handle.to_le_bytes());
        handle
    }

    /// `sceAvPlayerAddSource` with `path` written to guest memory.
    pub fn add_source(self: &Arc<Self>, handle: u64, path: &str) -> Result<u64, RegistryError> {
        self.poke(NAME, format!("{path}\0").as_bytes());
        self.try_call("KMcEa+rHsIo", vec![handle, NAME])
    }

    /// The title's functions.
    fn function(self: &Arc<Self>, entry: u64, a: [u64; 4]) -> u64 {
        let name = match entry {
            0x9001 | 0x9003 => {
                let address = self
                    .heap
                    .fetch_add(a[2].next_multiple_of(a[1]), Ordering::SeqCst);
                let kind = if entry == 0x9003 {
                    "texture"
                } else {
                    "allocate"
                };
                self.note(format!("{kind} {:#x} {:#x} {:#x}", a[0], a[1], a[2]));
                return address;
            }
            0x9002 => "free",
            0x9004 => "free-texture",
            0x9011 => "open",
            0x9012 => "close",
            0x9013 => {
                let (at, length) = (a[2] as usize, a[3] as usize);
                let part = &self.file[at..(at + length).min(self.file.len())];
                self.poke(a[1], part);
                self.note(format!("read {at:#x} {length:#x}"));
                return part.len() as u64;
            }
            0x9014 => return self.file.len() as u64,
            0x9021 => {
                // a handler calls the library back: the stream count, from another thread
                let again = Arc::clone(self);
                let handle = self.word(HANDLE);
                let count = std::thread::spawn(move || again.call("hdTyRzCXQeQ", vec![handle]));
                let count = count.join().expect("re-entrant call");
                self.note(format!("event {:#x} {} streams {count:#x}", a[0], a[1]));
                return 0;
            }
            other => panic!("unknown guest function {other:#x}"),
        };
        self.note(format!("{name} {:#x} {:#x}", a[0], a[1]));
        0
    }

    fn note(&self, line: String) {
        self.log.lock().expect("log").push(line);
    }
}

struct Title {
    fixture: Arc<Fixture>,
    integers: Vec<u64>,
}

impl Args for Title {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        assert!(output.len() <= 4096, "a memory request of {}", output.len());
        vec_memory::read(&self.fixture.memory, address, output)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        assert!(input.len() <= 4096, "a memory request of {}", input.len());
        vec_memory::write(&self.fixture.memory, address, input)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let GuestCall::Function { entry, arguments } = call else {
            return Err(RegistryError::new(
                "test guest call",
                "operation",
                "invalid",
            ));
        };
        let value = self.fixture.function(entry, arguments);
        Ok(GuestCallResult { thread: 0, value })
    }
}
