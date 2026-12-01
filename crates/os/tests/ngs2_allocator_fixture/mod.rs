//! A title whose two allocator handlers record what they are given, call the library back, and
//! answer as a test asks. Every buffer they give is another one.
#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

use crate::support::{fixture_memory, vec_memory};

pub(crate) const VOICE: &str = "MwmHz8pAdAo";
pub(crate) const ALLOCATE: u64 = 0x5000;
pub(crate) const FREE: u64 = 0x6000;
pub(crate) const USER_DATA: u64 = 0x1234_5678_9abc;
pub(crate) const ALLOCATOR: u64 = 0x1000;
pub(crate) const OUT: u64 = 0x1040;
pub(crate) const INFO: u64 = 0x1080;
pub(crate) const BUFFERS: u64 = 0x10_0000;

/// A handler that was called, and the information it was given.
pub(crate) type Handled = (u64, [u64; 8]);

/// What the handlers answer, whether the first one gives a buffer, and whether calling one
/// fails.
#[derive(Clone, Copy)]
pub(crate) struct Answers {
    pub allocate: u64,
    pub free: u64,
    pub gives: bool,
    pub stops: bool,
}

pub(crate) const WORKS: Answers = Answers {
    allocate: 0,
    free: 0,
    gives: true,
    stops: false,
};

pub(crate) struct Title {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
    handled: Mutex<Vec<Handled>>,
    given: Mutex<u64>,
    pub answers: Mutex<Answers>,
}

struct Arguments<'a>(&'a Title, &'a [u64]);

impl Args for Arguments<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.0.memory, address, out)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.0.memory, address, input)
    }

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        _: u32,
        _: u64,
        _: u64,
        alignment: u64,
    ) -> Result<u64, RegistryError> {
        vec_memory::map(&self.0.memory, hint, size, alignment)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let GuestCall::Function { entry, arguments } = call else {
            return Err(RegistryError::new("test", "guest call", "invalid"));
        };
        let (title, info) = (self.0, arguments[0]);
        let given = (entry, title.words(info));
        title.handled.lock().expect("handled").push(given);
        // The library is not locked: a handler can call it.
        let answer = title.call(VOICE, &[0x9999, 0, OUT]);
        assert_eq!(answer, Ok(0x804a_8202), "no such rack");
        let answers = *title.answers.lock().expect("answers");
        if answers.stops {
            return Err(RegistryError::new("test", "handler", "stopped"));
        }
        if entry == ALLOCATE && answers.gives {
            let mut given = title.given.lock().expect("given");
            *given += 1;
            self.write_memory(info, &(*given * BUFFERS).to_le_bytes())?;
            // what else it leaves there is given back to the other handler
            self.write_memory(info + 16, &given.to_le_bytes())?;
        }
        let allocating = entry == ALLOCATE;
        Ok(GuestCallResult {
            thread: 1,
            value: if allocating {
                answers.allocate
            } else {
                answers.free
            },
        })
    }
}

impl Title {
    pub fn new() -> Self {
        let mut registry = Registry::default();
        os::register_ngs2(&mut registry).expect("ngs2");
        let title = Self {
            registry,
            memory: fixture_memory(0x1000),
            handled: Mutex::default(),
            given: Mutex::default(),
            answers: Mutex::new(WORKS),
        };
        for (index, word) in [ALLOCATE, FREE, USER_DATA].into_iter().enumerate() {
            title.put(ALLOCATOR + index as u64 * 8, word);
        }
        title
    }

    pub fn call(&self, nid: &str, integers: &[u64]) -> Result<u64, String> {
        let args = Arguments(self, integers);
        let call = Call {
            backend: Backend::Lift,
            thread: 1,
            module: "libSceNgs2",
            nid,
            caller: 0x4000,
            args: &args,
        };
        match self
            .registry
            .call(call)
            .map_err(|error| error.to_string())?
        {
            Value::Integer(value) => Ok(value),
            Value::Float(_) => Err("a float".to_owned()),
        }
    }

    pub fn put(&self, address: u64, word: u64) {
        vec_memory::write(&self.memory, address, &word.to_le_bytes()).expect("put");
    }

    pub fn words(&self, address: u64) -> [u64; 8] {
        let mut bytes = [0; 64];
        vec_memory::read(&self.memory, address, &mut bytes).expect("words");
        let word = |index: usize| bytes[index * 8..index * 8 + 8].try_into().expect("word");
        std::array::from_fn(|index| u64::from_le_bytes(word(index)))
    }

    /// How many bytes of guest memory there are, with what the library mapped.
    pub fn memory(&self) -> usize {
        self.memory.lock().expect("memory").len()
    }

    /// The handler calls since the last time this was asked.
    pub fn handled(&self) -> Vec<Handled> {
        std::mem::take(&mut *self.handled.lock().expect("handled"))
    }
}
