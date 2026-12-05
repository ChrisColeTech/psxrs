#![allow(clippy::expect_used)]

//! `sceKernelMlock` checks that a range is committed; `sceKernelMtypeprotect` refuses a range
//! with flexible memory and otherwise protects it as `sceKernelMprotect` does.

use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

const MLOCK: &str = "3k6kx-zOOSQ";
const MTYPEPROTECT: &str = "9bfdLIyuwCY";
const MAP_FLEXIBLE: &str = "IWIBBdTHit4";
const INVALID: u64 = 0x8002_0016;
const NO_MEMORY: u64 = 0x8002_000c;
const NOT_SUPPORTED: u64 = 0x8002_002d;
const PAGE: u64 = 0x4000;
/// The committed range of the fixture backend.
const COMMITTED: (u64, u64) = (0x10_0000, 0x20_0000);
/// Where the fixture maps flexible memory, and where `*inout` lives.
const FLEXIBLE: u64 = 0x40_0000;
const INOUT: u64 = 0x1000;

#[derive(Default)]
struct Guest {
    /// Every `protect_memory` call: start, size, protection.
    protects: Mutex<Vec<(u64, u64, u32)>>,
}

struct Arguments<'a>(&'a Guest, [u64; 4]);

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
    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        assert_eq!(address, INOUT);
        bytes.fill(0);
        Ok(())
    }
    fn write_memory(&self, address: u64, _: &[u8]) -> Result<(), RegistryError> {
        assert_eq!(address, INOUT);
        Ok(())
    }
    fn map_memory(
        &self,
        _: u64,
        _: u64,
        _: u32,
        _: u64,
        _: u64,
        _: u64,
    ) -> Result<u64, RegistryError> {
        Ok(FLEXIBLE)
    }
    fn protect_memory(&self, start: u64, size: u64, bits: u32) -> Result<(), RegistryError> {
        self.0
            .protects
            .lock()
            .expect("protects")
            .push((start, size, bits));
        Ok(())
    }
    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        Ok(address >= COMMITTED.0 && address + size <= COMMITTED.1)
    }
}

fn registry() -> Registry {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    os::register_flexible_memory(&mut registry, 0x1000_0000).expect("flexible");
    registry
}

fn call(registry: &Registry, guest: &Guest, nid: &str, args: [u64; 4]) -> u64 {
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &Arguments(guest, args),
    };
    match registry.call(call).expect("call") {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

#[test]
fn mlock_rounds_to_pages_and_needs_every_page_committed() {
    let (registry, guest) = (registry(), Guest::default());
    let (start, end) = COMMITTED;
    assert_eq!(
        call(&registry, &guest, MLOCK, [start + 1, end - start - 1, 0, 0]),
        0
    );
    assert_eq!(
        call(&registry, &guest, MLOCK, [end - 8, 9, 0, 0]),
        NO_MEMORY
    );
    assert_eq!(
        call(&registry, &guest, MLOCK, [0x8000, 0, 0, 0]),
        0,
        "an empty range"
    );
    assert_eq!(
        call(&registry, &guest, MLOCK, [u64::MAX - 8, 16, 0, 0]),
        INVALID
    );
}

#[test]
fn mtypeprotect_refuses_flexible_memory_and_protects_the_rest() {
    let (registry, guest) = (registry(), Guest::default());
    assert_eq!(
        call(&registry, &guest, MAP_FLEXIBLE, [INOUT, 2 * PAGE, 3, 0]),
        0
    );
    let (start, end) = COMMITTED;
    assert_eq!(
        call(&registry, &guest, MTYPEPROTECT, [start, end - start, 3, 1]),
        0
    );
    let across = [FLEXIBLE - PAGE, 2 * PAGE, 3, 1];
    assert_eq!(call(&registry, &guest, MTYPEPROTECT, across), NOT_SUPPORTED);
    assert_eq!(
        call(&registry, &guest, MTYPEPROTECT, [FLEXIBLE, 0, 3, 1]),
        0
    );
    let protects = guest.protects.lock().expect("protects").clone();
    assert_eq!(
        protects,
        [(start, end - start, 1)],
        "only the direct range was protected"
    );
}
