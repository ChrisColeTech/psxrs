#![allow(clippy::expect_used)]

use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

const ALLOCATE: &str = "rTXw65xmLIA";
const MAP: &str = "L-Q3LEjIbgA";
const RELEASE: &str = "MBuItvba6z8";
const CHECKED: &str = "hwVSPCmp5tM";
const PAGE: u64 = 0x4000;
const SIZE: u64 = 0x1_2000_0000;
const INVALID: u64 = 0x8002_0016;

/// One output word at 0x1000, mappings at their hint, and a record of what was unmapped.
#[derive(Default)]
struct Guest {
    word: Mutex<u64>,
    unmapped: Mutex<Vec<(u64, u64)>>,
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

    fn read_memory(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.copy_from_slice(&self.0.word.lock().expect("word").to_le_bytes());
        Ok(())
    }

    fn write_memory(&self, _: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        *self.0.word.lock().expect("word") = u64::from_le_bytes(bytes.try_into().expect("8"));
        Ok(())
    }

    fn map_memory(
        &self,
        hint: u64,
        _: u64,
        _: u32,
        _: u64,
        _: u64,
        _: u64,
    ) -> Result<u64, RegistryError> {
        Ok(hint)
    }

    fn unmap_memory(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.0.unmapped.lock().expect("list").push((address, size));
        Ok(())
    }
}

fn call(registry: &Registry, guest: &Guest, nid: &str, integers: Vec<u64>) -> u64 {
    let args = Query(guest, integers);
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &args,
    };
    match registry.call(call).expect("call") {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

fn registry() -> Registry {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, SIZE).expect("startup");
    registry
}

/// A released range can be allocated again; releasing the middle of an allocation keeps both
/// ends; a zero length does nothing.
#[test]
fn a_released_range_is_free_again() {
    let (registry, guest) = (registry(), Guest::default());
    let allocate = |length: u64| {
        let result = call(
            &registry,
            &guest,
            ALLOCATE,
            vec![0, SIZE, length, 0, 0, 0x1000],
        );
        (result, *guest.word.lock().expect("word"))
    };
    assert_eq!(allocate(4 * PAGE), (0, 0));
    assert_eq!(allocate(PAGE), (0, 4 * PAGE));
    assert_eq!(call(&registry, &guest, RELEASE, vec![PAGE, 0]), 0);
    assert_eq!(
        allocate(PAGE),
        (0, 5 * PAGE),
        "a zero length released nothing"
    );
    assert_eq!(call(&registry, &guest, RELEASE, vec![PAGE, 2 * PAGE]), 0);
    assert_eq!(allocate(2 * PAGE), (0, PAGE), "the hole is found first");
    assert_eq!(allocate(PAGE), (0, 6 * PAGE), "both ends are still taken");
    assert_eq!(call(&registry, &guest, CHECKED, vec![0, 7 * PAGE]), 0);
    assert_eq!(allocate(7 * PAGE), (0, 0));
    assert!(guest.unmapped.lock().expect("list").is_empty());
}

/// The part of a direct mapping that shows the released range is unmapped, at the mapping's
/// own offset; what is left of the mapping is released by a later call, and the range can no
/// longer be mapped.
#[test]
fn mappings_of_a_released_range_are_unmapped() {
    let (registry, guest) = (registry(), Guest::default());
    let allocate = vec![0, SIZE, 8 * PAGE, 0, 0, 0x1000];
    assert_eq!(call(&registry, &guest, ALLOCATE, allocate), 0);
    let map = |address: u64, length: u64, physical: u64| {
        *guest.word.lock().expect("word") = address;
        let arguments = vec![0x1000, length, 3, 0x10, physical, 0];
        call(&registry, &guest, MAP, arguments)
    };
    assert_eq!(map(0x2_0000_0000, 4 * PAGE, 2 * PAGE), 0);
    assert_eq!(
        call(&registry, &guest, RELEASE, vec![3 * PAGE, 2 * PAGE]),
        0
    );
    let unmapped = || std::mem::take(&mut *guest.unmapped.lock().expect("list"));
    assert_eq!(unmapped(), [(0x2_0000_0000 + PAGE, 2 * PAGE)]);
    assert_eq!(call(&registry, &guest, RELEASE, vec![0, 8 * PAGE]), 0);
    let mut both = unmapped();
    both.sort_unstable();
    assert_eq!(
        both,
        [(0x2_0000_0000, PAGE), (0x2_0000_0000 + 3 * PAGE, PAGE)]
    );
    assert_eq!(map(0x2_0000_0000, PAGE, 0), INVALID, "nothing is allocated");
}
