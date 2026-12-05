//! A title for tests whose calls start threads, call guest functions or set errno: guest memory
//! at 0x1000, the thread pointer there too, and a record of the guest functions called.

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

#[path = "vec_memory.rs"]
pub(crate) mod vec_memory;

pub(crate) const MAIN: u64 = 1;
pub(crate) const STARTED: u64 = 2;

pub(crate) struct Title {
    pub registry: Registry,
    pub memory: Arc<Mutex<Vec<u8>>>,
    pub called: Mutex<Vec<(u64, [u64; 4])>>,
}

struct Arguments<'a> {
    title: &'a Title,
    integers: &'a [u64],
    thread: u64,
}

impl Title {
    pub fn new() -> Self {
        let mut registry = Registry::default();
        os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
        Self {
            registry,
            memory: Arc::new(Mutex::new(vec![0; 0x400])),
            called: Mutex::default(),
        }
    }

    /// `module:nid` called by main.
    pub fn call(&self, module: &str, nid: &str, integers: &[u64]) -> u64 {
        self.call_on(MAIN, module, nid, integers)
    }

    pub fn call_on(&self, thread: u64, module: &str, nid: &str, integers: &[u64]) -> u64 {
        let args = Arguments {
            title: self,
            integers,
            thread,
        };
        let call = Call {
            backend: Backend::Lift,
            thread,
            module,
            nid,
            caller: 0x4000,
            args: &args,
        };
        match self.registry.call(call).expect("call") {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        }
    }

    pub fn put(&self, address: u64, bytes: &[u8]) {
        vec_memory::write(&self.memory, address, bytes).expect("put");
    }

    pub fn get<const N: usize>(&self, address: u64) -> [u8; N] {
        let mut bytes = [0; N];
        vec_memory::read(&self.memory, address, &mut bytes).expect("get");
        bytes
    }
}

impl Args for Arguments<'_> {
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
        vec_memory::read(&self.title.memory, address, output)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.title.memory, address, input)
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        _protection: u32,
        _flags: u64,
        _physical: u64,
        alignment: u64,
    ) -> Result<u64, RegistryError> {
        vec_memory::map(&self.title.memory, hint, size, alignment)
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(vec_memory::BASE)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let thread = match call {
            GuestCall::Current => self.thread,
            GuestCall::Spawn(_) | GuestCall::Join { .. } => STARTED,
            GuestCall::Function { entry, arguments } => {
                let mut called = self.title.called.lock().expect("called");
                called.push((entry, arguments));
                0
            }
            _ => return Err(RegistryError::new("test", "guest call", "invalid")),
        };
        Ok(GuestCallResult { thread, value: 0 })
    }
}
