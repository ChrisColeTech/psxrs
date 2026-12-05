#![allow(clippy::expect_used, dead_code)]

//! A registry and guest memory for the socket tests, on a thread whose control block is at the
//! fixture's start (POSIX calls set errno at +0x30; libSceNet's errno slot needs a thread).

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};

use crate::support::{QueryArgs, fixture_memory, fixture_registry};

pub(crate) const NET: &str = "libSceNet";
pub(crate) const POSIX: &str = "libScePosix";
pub(crate) const BASE: u64 = 0x8041_0100;
const TCB: u64 = 0x1000;
const ERRNO: u64 = 0x30;

struct Threaded(QueryArgs);

impl Args for Threaded {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.integer(index)
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        self.0.read_memory(address, out)
    }
    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        self.0.write_memory(address, input)
    }
    fn map_memory(
        &self,
        a: u64,
        b: u64,
        c: u32,
        d: u64,
        e: u64,
        f: u64,
    ) -> Result<u64, RegistryError> {
        self.0.map_memory(a, b, c, d, e, f)
    }
    fn thread_pointer(&self) -> Option<u64> {
        Some(TCB)
    }
}

pub(crate) struct Fixture {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Fixture {
    pub(crate) fn new() -> Self {
        Self {
            registry: fixture_registry(),
            memory: fixture_memory(0x4000),
        }
    }
    pub(crate) fn call(
        &self,
        module: &str,
        nid: &str,
        integers: Vec<u64>,
    ) -> Result<u64, RegistryError> {
        let args = Threaded(QueryArgs {
            integers,
            memory: Arc::clone(&self.memory),
        });
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module,
            nid,
            caller: 0x4000,
            args: &args,
        };
        self.registry.call(call).map(|value| match value {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        })
    }
    pub(crate) fn net(&self, nid: &str, integers: Vec<u64>) -> u64 {
        self.call(NET, nid, integers).expect("libSceNet call")
    }
    /// A POSIX call's value, or its errno as `Err`.
    pub(crate) fn posix(&self, nid: &str, integers: Vec<u64>) -> Result<u64, u32> {
        let value = self.call(POSIX, nid, integers).expect("POSIX call");
        if value == u64::MAX {
            Err(self.word(TCB + ERRNO))
        } else {
            Ok(value)
        }
    }
    pub(crate) fn word(&self, at: u64) -> u32 {
        let bytes = self.get(at, 4);
        u32::from_le_bytes(bytes.try_into().expect("word"))
    }
    pub(crate) fn put(&self, at: u64, bytes: &[u8]) {
        let mut memory = self.memory.lock().expect("memory");
        let at = (at - 0x1000) as usize;
        memory[at..at + bytes.len()].copy_from_slice(bytes);
    }
    pub(crate) fn get(&self, at: u64, length: usize) -> Vec<u8> {
        let memory = self.memory.lock().expect("memory");
        let at = (at - 0x1000) as usize;
        memory[at..at + length].to_vec()
    }
    /// A guest `sockaddr_in` at `at`, a peer-to-peer socket's virtual port after it.
    pub(crate) fn address(&self, at: u64, family: u8, host: [u8; 4], ports: [u16; 2]) {
        let mut raw = [0u8; 16];
        raw[0] = 16;
        raw[1] = family;
        raw[2..4].copy_from_slice(&ports[0].to_be_bytes());
        raw[4..8].copy_from_slice(&host);
        raw[8..10].copy_from_slice(&ports[1].to_be_bytes());
        self.put(at, &raw);
    }
    /// The port getsockname reports for POSIX socket `socket` (address at 0x2100).
    pub(crate) fn port(&self, socket: u64) -> u16 {
        self.put(0x2120, &16u32.to_le_bytes());
        assert_eq!(
            self.posix("RenI1lL1WFk", vec![socket, 0x2100, 0x2120]),
            Ok(0)
        );
        let raw = self.get(0x2100, 4);
        u16::from_be_bytes([raw[2], raw[3]])
    }
}
