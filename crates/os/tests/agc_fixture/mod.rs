#![allow(dead_code)]

//! Guest memory with one AGC command buffer, calls with stack arguments, and a title callback
//! that can give the buffer new space.

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

use crate::support::{fixture_memory, fixture_registry, vec_memory};

/// The command buffer object, and the space its packets start in.
pub(crate) const BUFFER: u64 = 0x1000;
pub(crate) const PACKETS: u64 = 0x1100;
pub(crate) const CALLBACK: u64 = 0x1_4000_1234;
pub(crate) const USER: u64 = 0x5678;

pub(crate) type Calls = Arc<Mutex<Vec<(u64, [u64; 4])>>>;

pub(crate) struct Agc {
    pub(crate) registry: Registry,
    pub(crate) memory: Arc<Mutex<Vec<u8>>>,
    /// What the callback was called with.
    pub(crate) calls: Calls,
    /// The write position and the end the callback gives the buffer.
    pub(crate) grow: Option<[u64; 2]>,
}

struct Guest<'a> {
    agc: &'a Agc,
    integers: &'a [u64],
    stack: &'a [u64],
}

impl Args for Guest<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.agc.memory, address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.agc.memory, address, bytes)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let GuestCall::Function { entry, arguments } = call else {
            return Err(RegistryError::new("test", "guest call", "unexpected"));
        };
        self.agc
            .calls
            .lock()
            .expect("calls")
            .push((entry, arguments));
        if let Some([position, end]) = self.agc.grow {
            self.agc.put_wide(BUFFER + 0x10, position);
            self.agc.put_wide(BUFFER + 0x18, end);
        }
        Ok(GuestCallResult::default())
    }
}

/// A command buffer with `words` words of space and `kept` of them kept free.
pub(crate) fn agc(words: u64, kept: u32) -> Agc {
    let agc = Agc {
        registry: fixture_registry(),
        memory: fixture_memory(0x1000),
        calls: Calls::default(),
        grow: None,
    };
    agc.put_wide(BUFFER + 0x10, PACKETS);
    agc.put_wide(BUFFER + 0x18, PACKETS + words * 4);
    agc.put(BUFFER + 0x30, &[kept]);
    agc
}

impl Agc {
    /// Calls a libSceAgc function, whose first six arguments are `arguments`.
    pub(crate) fn call(&self, nid: &str, arguments: &[u64]) -> Result<u64, RegistryError> {
        self.call_in("libSceAgc", nid, arguments)
    }

    pub(crate) fn call_in(
        &self,
        module: &str,
        nid: &str,
        arguments: &[u64],
    ) -> Result<u64, RegistryError> {
        let (integers, stack) = arguments.split_at(arguments.len().min(6));
        let args = Guest {
            agc: self,
            integers,
            stack,
        };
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
            Value::Float(_) => unreachable!("integer result"),
        }
    }

    pub(crate) fn position(&self) -> u64 {
        let words = self.words(BUFFER + 0x10, 2);
        u64::from(words[0]) | u64::from(words[1]) << 32
    }

    pub(crate) fn words(&self, address: u64, count: usize) -> Vec<u32> {
        let mut bytes = vec![0; count * 4];
        vec_memory::read(&self.memory, address, &mut bytes).expect("read");
        let words = bytes.as_chunks::<4>().0.iter();
        words.map(|word| u32::from_le_bytes(*word)).collect()
    }

    pub(crate) fn put(&self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        vec_memory::write(&self.memory, address, &bytes).expect("write");
    }

    pub(crate) fn put_wide(&self, address: u64, value: u64) {
        self.put(address, &[value as u32, (value >> 32) as u32]);
    }

    /// A builder's packet: it is at the write position, which moves past exactly its words.
    pub(crate) fn builds(&self, nid: &str, arguments: &[u64], words: &[u32]) -> u64 {
        let at = self.position();
        let mut all = vec![BUFFER];
        all.extend(arguments);
        assert_eq!(self.call(nid, &all), Ok(at), "{nid}");
        assert_eq!(self.words(at, words.len()), words, "{nid}");
        let end = at + words.len() as u64 * 4;
        assert_eq!(self.position(), end, "{nid}");
        at
    }

    /// A builder that stops by name, with `named` in its message, and writes nothing.
    pub(crate) fn refuses(&self, nid: &str, arguments: &[u64], named: &str) {
        let at = self.position();
        let mut all = vec![BUFFER];
        all.extend(arguments);
        let error = self.call(nid, &all).expect_err(nid);
        assert_eq!(error.kind, "Unimplemented");
        assert!(error.to_string().contains(named), "{error}");
        assert_eq!(self.position(), at, "{nid}");
    }
}
