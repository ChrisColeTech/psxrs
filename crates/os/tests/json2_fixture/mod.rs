//! A "title" for libSceJson2: its memory, an allocator object whose vtable the library must
//! call through (a bump heap with a budget), a null access callback, and the calls the tests
//! repeat.
#![allow(clippy::expect_used)]

#[path = "../support/vec_memory.rs"]
mod vec_memory;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

pub(crate) const ALLOCATOR: u64 = 0x1100;
pub(crate) const TABLE: u64 = 0x1200;
pub(crate) const PARAMETER: u64 = 0x1300;
pub(crate) const INITIALIZER: u64 = 0x1340;
pub(crate) const VALUE: u64 = 0x1400;
const KEY: u64 = 0x1800;
const TEXT: u64 = 0x2000;
const HEAP: u64 = 0x4000;
pub(crate) const USER: u64 = 0xabcd;
const ALLOCATE: u64 = 0x7003;
const DEALLOCATE: u64 = 0x7004;
const NOTIFY: u64 = 0x7005;
pub(crate) const CALLBACK: u64 = 0x7010;

#[derive(Default)]
pub(crate) struct Title {
    memory: Arc<Mutex<Vec<u8>>>,
    next: Mutex<u64>,
    pub(crate) budget: Mutex<u64>,
    live: Mutex<BTreeMap<u64, u64>>,
    pub(crate) notified: Mutex<Vec<[u64; 4]>>,
    pub(crate) asked: Mutex<Vec<[u64; 4]>>,
    pub(crate) answer: Mutex<u64>,
}

/// The title, the integer arguments, and `xmm0`.
struct TitleArgs<'a>(&'a Title, Vec<u64>, u128);

impl Args for TitleArgs<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }
    fn xmm(&self, index: usize) -> Option<u128> {
        (index == 0).then_some(self.2)
    }
    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }
    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.0.memory, address, output)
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
    /// The title's functions, reached only through the addresses in its vtable.
    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let GuestCall::Function { entry, arguments } = call else {
            return Err(RegistryError::new("test", "guest call", "not a function"));
        };
        let title = self.0;
        let value = match entry {
            ALLOCATE => {
                assert_eq!((arguments[0], arguments[2]), (ALLOCATOR, USER));
                let mut budget = title.budget.lock().expect("budget");
                if *budget < arguments[1] {
                    0
                } else {
                    *budget -= arguments[1];
                    let mut next = title.next.lock().expect("next");
                    let block = *next;
                    *next += arguments[1].div_ceil(16) * 16;
                    title.live.lock().expect("live").insert(block, arguments[1]);
                    block
                }
            }
            DEALLOCATE => {
                assert_eq!((arguments[0], arguments[2]), (ALLOCATOR, USER));
                let freed = title.live.lock().expect("live").remove(&arguments[1]);
                assert!(freed.is_some(), "{:#x} was not allocated", arguments[1]);
                0
            }
            NOTIFY => {
                title.notified.lock().expect("notified").push(arguments);
                0
            }
            CALLBACK => {
                title.asked.lock().expect("asked").push(arguments);
                *title.answer.lock().expect("answer")
            }
            other => {
                let detail = format!("the library called {other:#x}");
                return Err(RegistryError::new("test", "guest call", detail));
            }
        };
        Ok(GuestCallResult { thread: 2, value })
    }
}

pub(crate) struct Run {
    registry: Registry,
    pub(crate) title: Title,
}

impl Run {
    pub(crate) fn new() -> Self {
        let mut registry = Registry::default();
        os::register_json2(&mut registry).expect("register");
        let title = Title::default();
        title.memory.lock().expect("memory").resize(0x8000, 0);
        *title.next.lock().expect("next") = HEAP;
        *title.budget.lock().expect("budget") = 0x4000;
        let run = Self { registry, title };
        run.put(ALLOCATOR, &TABLE.to_le_bytes());
        let table = [0x7001, 0x7002, ALLOCATE, DEALLOCATE, NOTIFY];
        for (slot, entry) in table.iter().enumerate() {
            run.put(TABLE + slot as u64 * 8, &u64::to_le_bytes(*entry));
        }
        run.put(PARAMETER, &ALLOCATOR.to_le_bytes());
        run.put(PARAMETER + 8, &USER.to_le_bytes());
        run
    }

    pub(crate) fn call(&self, nid: &str, integers: &[u64]) -> u64 {
        self.call_real(nid, integers, 0.0)
    }

    /// A call whose floating-point argument (`xmm0`) is `real`.
    pub(crate) fn call_real(&self, nid: &str, integers: &[u64], real: f64) -> u64 {
        self.try_call(nid, integers, real).expect("call")
    }

    pub(crate) fn try_call(
        &self,
        nid: &str,
        integers: &[u64],
        real: f64,
    ) -> Result<u64, RegistryError> {
        let args = TitleArgs(&self.title, integers.to_vec(), u128::from(real.to_bits()));
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module: "libSceJson2",
            nid,
            caller: 0x4000,
            args: &args,
        };
        Ok(match self.registry.call(call)? {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        })
    }

    pub(crate) fn put(&self, address: u64, bytes: &[u8]) {
        vec_memory::write(&self.title.memory, address, bytes).expect("write");
    }

    pub(crate) fn word(&self, address: u64) -> u64 {
        let mut bytes = [0; 8];
        vec_memory::read(&self.title.memory, address, &mut bytes).expect("read");
        u64::from_le_bytes(bytes)
    }

    /// The type of the `Value` at `value`.
    pub(crate) fn kind(&self, value: u64) -> u64 {
        self.word(value + 0x18) >> 32
    }

    pub(crate) fn text(&self, address: u64) -> String {
        let memory = self.title.memory.lock().expect("memory");
        let bytes = &memory[(address - 0x1000) as usize..];
        let end = bytes.iter().position(|byte| *byte == 0);
        String::from_utf8(bytes[..end.expect("terminated")].to_vec()).expect("text")
    }

    /// The text of the `String` object at `string`.
    pub(crate) fn string(&self, string: u64) -> String {
        match self.word(string) {
            0 => String::new(),
            text => self.text(text),
        }
    }

    pub(crate) fn parse(&self, text: &str) -> u64 {
        self.put(TEXT, text.as_bytes());
        self.put(TEXT + text.len() as u64, &[0]);
        self.call("S5JxQnoGF3E", &[VALUE, TEXT, text.len() as u64])
    }

    pub(crate) fn member(&self, value: u64, key: &str) -> u64 {
        self.put(KEY, key.as_bytes());
        self.put(KEY + key.len() as u64, &[0]);
        self.call("HwDt5lD9Bfo", &[value, KEY])
    }

    pub(crate) fn element(&self, value: u64, index: u64) -> u64 {
        self.call("XlWbvieLj2M", &[value, index])
    }

    /// How many blocks the title's allocator has out.
    pub(crate) fn live(&self) -> usize {
        self.title.live.lock().expect("live").len()
    }

    /// The initializer started over the title's allocator, and a null `Value`.
    pub(crate) fn start(&self) {
        assert_eq!(self.call("6qFqND4iwPA", &[INITIALIZER]), INITIALIZER);
        assert_eq!(self.call("Cxwy7wHq4J0", &[INITIALIZER, PARAMETER]), 0);
        assert_eq!(self.call("qBMjqyBn3OM", &[VALUE]), VALUE);
    }
}
