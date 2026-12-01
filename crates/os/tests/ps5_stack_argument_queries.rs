#![allow(clippy::expect_used)]

//! PS5 calls whose later arguments are on the stack: the name of a named direct mapping, and
//! the last fields of a display-buffer attribute. And the flexible mapping's internal name.

mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const MAP_NAMED: &str = "NcaWUxfMNIQ";
const ALLOCATE_MAIN: &str = "B+vc2AO2Zrc";
const MAP_FLEXIBLE: &str = "4h6F1LLbTiw";
const SET_ATTRIBUTE: &str = "PjS5uASwcV8";
const PAGE: u64 = 0x4000;
const OUT: u64 = 0x1000;
const NAME: u64 = 0x1100;
const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const NAME_TOO_LONG: u64 = 0x8002_003f;
const INVALID_ADDRESS: u64 = 0x8029_0002;
const MAPPED: u64 = 0x9_0000_0000;

struct StackArgs {
    integers: Vec<u64>,
    stack: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for StackArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.memory, address, output)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.memory, address, input)
    }

    fn map_memory(
        &self,
        _hint: u64,
        _size: u64,
        _protection: u32,
        _flags: u64,
        _physical: u64,
        _alignment: u64,
    ) -> Result<u64, RegistryError> {
        Ok(MAPPED)
    }
}

type Memory = Arc<Mutex<Vec<u8>>>;

fn call(
    registry: &Registry,
    memory: &Memory,
    (module, nid): (&str, &str),
    integers: Vec<u64>,
    stack: Vec<u64>,
) -> u64 {
    let args = StackArgs {
        integers,
        stack,
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module,
        nid,
        caller: 0x4000,
        args: &args,
    };
    let Value::Integer(value) = registry.call(call).expect("call") else {
        unreachable!("integer result");
    };
    value
}

fn read(memory: &Memory, address: u64) -> u64 {
    let mut bytes = [0; 8];
    vec_memory::read(memory, address, &mut bytes).expect("read");
    u64::from_le_bytes(bytes)
}

#[test]
fn a_named_direct_mapping_checks_its_name_first() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x400);
    let allocate = vec![PAGE, 0, 3, OUT];
    let allocated = query(&registry, "libkernel", ALLOCATE_MAIN, allocate, &memory);
    assert_eq!(allocated, 0);
    let start = read(&memory, OUT);
    let map = |physical, name| {
        let integers = vec![OUT, PAGE, 3, 0, physical, 0];
        call(
            &registry,
            &memory,
            ("libkernel", MAP_NAMED),
            integers,
            vec![name],
        )
    };
    // The physical range was never allocated; the name is still refused first.
    let unallocated = start + 0x100 * PAGE;
    assert_eq!(map(unallocated, 0), FAULT);
    assert_eq!(map(unallocated, 0x9000_0000), FAULT);
    vec_memory::write(&memory, NAME, &[b'n'; 40]).expect("name");
    assert_eq!(map(unallocated, NAME), NAME_TOO_LONG);
    vec_memory::write(&memory, NAME + 31, &[0]).expect("name");
    assert_eq!(map(unallocated, NAME), INVALID);
    assert_eq!(map(start, NAME), 0);
    assert_eq!(read(&memory, OUT), MAPPED);
    // A name that ends with its mapping is read no further.
    assert_eq!(map(start, 0x1000 + 0x400 - 1), 0);
}

#[test]
fn the_internal_flexible_name_is_the_flexible_mapping() {
    let mut registry = fixture_registry();
    os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    assert!(!registry.contains("libkernel", MAP_FLEXIBLE));
    let mut registry = fixture_registry();
    os::register_flexible_memory(&mut registry, 0x1000_0000).expect("flexible");
    os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    let memory = fixture_memory(0x400);
    let map = |length, name| {
        let integers = vec![OUT, length, 3, 0, name];
        call(
            &registry,
            &memory,
            ("libkernel", MAP_FLEXIBLE),
            integers,
            vec![],
        )
    };
    assert_eq!(map(PAGE + 1, NAME), INVALID);
    assert_eq!(map(PAGE, 0), FAULT);
    assert_eq!(map(PAGE, NAME), 0);
    assert_eq!(read(&memory, OUT), MAPPED);
}

#[test]
fn a_buffer_attribute_holds_every_argument() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x400);
    vec_memory::write(&memory, OUT, &[0xff; 0x58]).expect("fill");
    let format = 0x8000_0000_2200_0000;
    let set = |address| {
        let integers = vec![address, format, 1, 3840, 2160, 0x55];
        let stack = vec![0xffff_ffff_0000_0007, 0x1122_3344_5566_7788];
        let target = ("libSceVideoOut", SET_ATTRIBUTE);
        call(&registry, &memory, target, integers, stack)
    };
    assert_eq!(set(0), INVALID_ADDRESS);
    assert_eq!(read(&memory, OUT), u64::MAX);
    assert_eq!(set(OUT), 0);
    let words: Vec<u64> = (0..11)
        .map(|index| read(&memory, OUT + index * 8))
        .collect();
    let expected = [
        1 << 32,
        3840 << 32,
        2160,
        0x55,
        format,
        0x1122_3344_5566_7788,
        7,
        0,
        0,
        0,
        u64::MAX,
    ];
    assert_eq!(words, expected);
}
