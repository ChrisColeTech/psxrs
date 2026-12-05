#![allow(clippy::expect_used)]

//! `sceKernelVirtualQuery` over direct mappings (rps5e `memory.rs:3134-3170`), with GTA VI's
//! own sequence: a direct allocation of type 0xb mapped with protection 0xf3, then queried.

use std::collections::BTreeMap;
use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

const ALLOCATE: &str = "rTXw65xmLIA";
const MAP: &str = "L-Q3LEjIbgA";
const QUERY: &str = "rVjRvHJ0X6c";
const SIZE: u64 = 0x1_0000_0000;
const OUT: u64 = 0x10;
const INFO: u64 = 0x100;
const AT: u64 = 0x104a_e000_0000;
const LENGTH: u64 = 0x10_0000;

/// Sparse guest bytes, and the mappings made: start to end and protection.
#[derive(Default)]
struct Guest {
    bytes: Mutex<BTreeMap<u64, u8>>,
    mapped: Mutex<BTreeMap<u64, (u64, u32)>>,
}

struct Query<'a>(&'a Guest, Vec<u64>);

impl Args for Query<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.bytes.lock().expect("bytes");
        for (offset, byte) in bytes.iter_mut().enumerate() {
            *byte = memory.get(&(address + offset as u64)).copied().unwrap_or(0);
        }
        Ok(())
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.bytes.lock().expect("bytes");
        for (offset, byte) in bytes.iter().enumerate() {
            memory.insert(address + offset as u64, *byte);
        }
        Ok(())
    }

    fn map_memory(&self, hint: u64, size: u64, protection: u32, _: u64, _: u64, _: u64) -> Answer {
        let mut mapped = self.0.mapped.lock().expect("mapped");
        mapped.insert(hint, (hint + size, protection));
        Ok(hint)
    }

    fn memory_protection(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        let mapped = self.0.mapped.lock().expect("mapped");
        let held = mapped.range(..=address).next_back();
        Ok(held
            .filter(|(_, (end, _))| address < *end)
            .map(|(_, (_, bits))| *bits))
    }
}

type Answer = Result<u64, RegistryError>;

fn call(registry: &Registry, guest: &Guest, nid: &str, integers: Vec<u64>) -> Answer {
    let args = Query(guest, integers);
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &args,
    };
    registry.call(call).map(|value| match value {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    })
}

#[test]
fn a_direct_mapping_is_described() {
    let mut registry = Registry::default();
    let services = os::register_kernel(&mut registry, SIZE).expect("startup");
    services.accept_any_direct_memory_type();
    let guest = Guest::default();
    let call = |nid, integers| call(&registry, &guest, nid, integers);
    let allocate = vec![0, SIZE, LENGTH, 0, 0xb, OUT];
    assert_eq!(call(ALLOCATE, allocate), Ok(0));
    let physical = {
        let mut word = [0; 8];
        Query(&guest, vec![])
            .read_memory(OUT, &mut word)
            .expect("out");
        u64::from_le_bytes(word)
    };
    Query(&guest, vec![])
        .write_memory(OUT, &AT.to_le_bytes())
        .expect("hint");
    assert_eq!(call(MAP, vec![OUT, LENGTH, 0xf3, 0x10, physical, 0]), Ok(0));
    assert_eq!(call(QUERY, vec![AT + 0x40, 0, INFO, 0x48]), Ok(0));
    let mut info = [0u8; 0x48];
    Query(&guest, vec![])
        .read_memory(INFO, &mut info)
        .expect("info");
    let wide = |at: usize| u64::from_le_bytes(info[at..at + 8].try_into().expect("8"));
    let word = |at: usize| u32::from_le_bytes(info[at..at + 4].try_into().expect("4"));
    assert_eq!((wide(0), wide(8), wide(16)), (AT, AT + LENGTH, physical));
    assert_eq!((word(24), word(28), info[32]), (0xf3, 0xb, 0x12));
    assert_eq!(
        call(QUERY, vec![AT, 0, INFO, 0x40]),
        Ok(0x8002_0016),
        "the size"
    );
    assert_eq!(
        call(QUERY, vec![AT, 2, INFO, 0x48]),
        Ok(0x8002_0016),
        "the flags"
    );
    assert_eq!(
        call(QUERY, vec![0x9000, 0, INFO, 0x48]),
        Ok(0x8002_000d),
        "nothing there"
    );
    let error = call(QUERY, vec![0x9000, 1, INFO, 0x48]).expect_err("a search");
    assert!(
        error.to_string().contains("not a direct mapping"),
        "{error}"
    );
}
