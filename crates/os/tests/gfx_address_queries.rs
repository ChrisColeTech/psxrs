#![allow(clippy::expect_used)]

//! The gfx-address tag over a committed range: a tagged pointer resolves to the CPU address only
//! when the guest committed and CPU-mapped the low range; one that names GPU-only memory is
//! refused. The direct-memory allocation list is walked to its end (the list walk terminates).
//!
//! The ranges and the tag are Second Son's: its heap is `0x8_6801_4000 + 0xb7ff0000` and its
//! GNM shader registers carry `0x2_03c0_1690_0` (docs/waves/M7.md §21.3).

use std::collections::BTreeMap;
use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

const ASK: &str = "WFcfL2lzido";
const QUERY: &str = "rVjRvHJ0X6c";
const ALLOCATE: &str = "rTXw65xmLIA";
const MAP: &str = "L-Q3LEjIbgA";
const DIRECT_QUERY: &str = "BHouLQzh0X0";
const TAG: u64 = 2 << 40;
const HEAP: u64 = 0x8_6801_4000;
const HEAP_SIZE: u64 = 0xb7ff_0000;
const MAP_AT: u64 = HEAP + 0x1000_0000;
const GPU_ONLY: u64 = HEAP + 0x2000_0000;
const GPU_ONLY_SIZE: u64 = 0x10_0000;
const OUT: u64 = 0x100;
const INFO: u64 = 0x200;
const DIRECT_SIZE: u64 = 0x1_2000_0000;
const PAGE: u64 = 0x4000;
const ACCESS: u64 = 0x8002_000d;

#[derive(Default)]
struct Guest {
    bytes: Mutex<BTreeMap<u64, u8>>,
}

fn word(memory: &Mutex<BTreeMap<u64, u8>>, at: u64) -> u64 {
    let bytes = memory.lock().expect("bytes");
    let mut out = [0u8; 8];
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = bytes.get(&(at + index as u64)).copied().unwrap_or(0);
    }
    u64::from_le_bytes(out)
}

struct Numbers<'a> {
    guest: &'a Guest,
    integers: Vec<u64>,
}

impl Args for Numbers<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.guest.bytes.lock().expect("bytes");
        for (offset, byte) in bytes.iter_mut().enumerate() {
            *byte = memory.get(&(address + offset as u64)).copied().unwrap_or(0);
        }
        Ok(())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.guest.bytes.lock().expect("bytes");
        for (offset, byte) in bytes.iter().enumerate() {
            memory.insert(address + offset as u64, *byte);
        }
        Ok(())
    }
    fn map_memory(
        &self,
        hint: u64,
        _size: u64,
        _protection: u32,
        _flags: u64,
        _physical: u64,
        _alignment: u64,
    ) -> Result<u64, RegistryError> {
        let at = if hint == 0 { MAP_AT } else { hint };
        Ok(at)
    }
    fn memory_region(&self, address: u64) -> Result<Option<(u64, u64, u32)>, RegistryError> {
        if (GPU_ONLY..GPU_ONLY + GPU_ONLY_SIZE).contains(&address) {
            return Ok(Some((GPU_ONLY, GPU_ONLY + GPU_ONLY_SIZE, 0x30)));
        }
        Ok((HEAP..HEAP + HEAP_SIZE)
            .contains(&address)
            .then_some((HEAP, HEAP + HEAP_SIZE, 0x33)))
    }
    fn memory_protection(&self, address: u64) -> Result<Option<u32>, RegistryError> {
        Ok(self
            .memory_region(address)?
            .map(|(_, _, protection)| protection))
    }
    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        Ok((HEAP..HEAP + HEAP_SIZE).contains(&address) && address + size <= HEAP + HEAP_SIZE)
    }
}

fn call(
    registry: &Registry,
    guest: &Guest,
    nid: &str,
    integers: Vec<u64>,
) -> Result<u64, RegistryError> {
    let args = Numbers { guest, integers };
    registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module: "libkernel",
            nid,
            caller: 0x4000,
            args: &args,
        })
        .map(|value| match value {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        })
}

#[test]
fn a_tagged_committed_address_is_described_at_the_tag() {
    let mut registry = Registry::default();
    os::register_kernel(&mut registry, DIRECT_SIZE).expect("startup");
    let guest = Guest::default();
    let at = HEAP + 0x1b87_3020;
    assert_eq!(
        call(&registry, &guest, ASK, vec![at, OUT, OUT + 8, OUT + 0x10]),
        Ok(0)
    );
    assert_eq!(word(&guest.bytes, OUT), HEAP);
    assert_eq!(word(&guest.bytes, OUT + 8), HEAP + HEAP_SIZE);
    assert_eq!(word(&guest.bytes, OUT + 0x10), 0x33);
    assert_eq!(
        call(
            &registry,
            &guest,
            ASK,
            vec![TAG | at, OUT, OUT + 8, OUT + 0x10]
        ),
        Ok(0)
    );
    assert_eq!(word(&guest.bytes, OUT), TAG | HEAP);
    assert_eq!(word(&guest.bytes, OUT + 8), TAG | (HEAP + HEAP_SIZE));
    assert_eq!(word(&guest.bytes, OUT + 0x10), 0x33);
}

#[test]
fn a_tagged_address_without_a_cpu_mapping_is_refused() {
    let mut registry = Registry::default();
    os::register_kernel(&mut registry, DIRECT_SIZE).expect("startup");
    let guest = Guest::default();
    // The null page and the stack address the masked walk reached next in the run: neither is
    // committed, so neither may be dereferenced as a CPU pointer.
    assert_eq!(
        call(&registry, &guest, ASK, vec![TAG, OUT, INFO, INFO + 0x20]),
        Ok(ACCESS)
    );
    assert_eq!(
        call(
            &registry,
            &guest,
            ASK,
            vec![TAG | 0x3_0020_0000, OUT, INFO, INFO + 0x20]
        ),
        Ok(ACCESS)
    );
    // A range the guest committed for the GPU alone is not a CPU pointer either.
    assert_eq!(
        call(
            &registry,
            &guest,
            ASK,
            vec![TAG | GPU_ONLY, OUT, INFO, INFO + 0x20]
        ),
        Ok(ACCESS)
    );
}

#[test]
fn a_direct_mapping_is_described_at_its_gfx_address() {
    let mut registry = Registry::default();
    os::register_kernel(&mut registry, DIRECT_SIZE).expect("startup");
    let guest = Guest::default();
    let allocate = vec![0, DIRECT_SIZE, 0x10000, 0, 0, OUT];
    assert_eq!(call(&registry, &guest, ALLOCATE, allocate), Ok(0));
    let physical = word(&guest.bytes, OUT);
    assert_eq!(
        call(
            &registry,
            &guest,
            MAP,
            vec![MAP_AT, 0x10000, 0x33, 0, physical, 0]
        ),
        Ok(0)
    );
    assert_eq!(
        call(
            &registry,
            &guest,
            QUERY,
            vec![TAG | (MAP_AT + 0x40), 0, INFO, 0x48]
        ),
        Ok(0)
    );
    assert_eq!(word(&guest.bytes, INFO), TAG | MAP_AT);
    assert_eq!(word(&guest.bytes, INFO + 8), TAG | (MAP_AT + 0x10000));
    assert_eq!(word(&guest.bytes, INFO + 16), physical);
}

#[test]
fn the_direct_allocation_list_walk_terminates() {
    let mut registry = Registry::default();
    os::register_kernel(&mut registry, DIRECT_SIZE).expect("startup");
    let guest = Guest::default();
    for _ in 0..3 {
        assert_eq!(
            call(
                &registry,
                &guest,
                ALLOCATE,
                vec![0, DIRECT_SIZE, PAGE, 2 * PAGE, 0, OUT]
            ),
            Ok(0)
        );
    }
    let mut seen = 0;
    let mut at = 0;
    loop {
        let answer = call(&registry, &guest, DIRECT_QUERY, vec![at, 1, INFO, 0x18]);
        if answer == Ok(ACCESS) {
            break;
        }
        assert_eq!(answer, Ok(0));
        let start = word(&guest.bytes, INFO);
        let end = word(&guest.bytes, INFO + 8);
        assert!(end > start);
        at = end;
        seen += 1;
        assert!(seen <= 3, "the direct list did not terminate");
    }
    assert_eq!(seen, 3);
}
