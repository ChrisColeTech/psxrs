#![allow(clippy::expect_used)]

//! The PS5 direct-memory forms share the PS4 allocator and its checks.

mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const INVALID: u64 = 0x8002_0016;
const AGAIN: u64 = 0x8002_0023;
const ALLOCATE: &str = "rTXw65xmLIA";
const ALLOCATE_MAIN: &str = "B+vc2AO2Zrc";
const MAP2: &str = "BQQniolj9tQ";
const PAGE: u64 = 0x4000;
/// The fixture registry's direct-memory size.
const SIZE: u64 = 0x1_2000_0000;
const OUT: u64 = 0x1000;

/// Register arguments plus stack arguments (the seventh argument onward).
struct StackArgs {
    integers: Vec<u64>,
    stack: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
    mapped: Mutex<Vec<(u64, u64, u64, u64)>>,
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

    /// Records (hint, size, physical, alignment) and maps at a fixed address.
    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        _protection: u32,
        _flags: u64,
        physical: u64,
        alignment: u64,
    ) -> Result<u64, RegistryError> {
        let mut mapped = self.mapped.lock().expect("mapped");
        mapped.push((hint, size, physical, alignment));
        Ok(0x9_0000_0000)
    }
}

fn u64_at(memory: &Mutex<Vec<u8>>, at: usize) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("memory")[at..at + 8]
            .try_into()
            .expect("u64"),
    )
}

fn map2(
    registry: &Registry,
    memory: &Arc<Mutex<Vec<u8>>>,
    integers: Vec<u64>,
    alignment: u64,
) -> (u64, Vec<(u64, u64, u64, u64)>) {
    let args = StackArgs {
        integers,
        stack: vec![alignment],
        memory: Arc::clone(memory),
        mapped: Mutex::new(Vec::new()),
    };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid: MAP2,
        caller: 0x4000,
        args: &args,
    };
    let Value::Integer(result) = registry.call(call).expect("call") else {
        unreachable!("integer result");
    };
    let mapped = args.mapped.lock().expect("mapped").clone();
    (result, mapped)
}

#[test]
fn main_allocation_searches_the_whole_range_with_the_shared_allocator() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x20);
    let main = |args| query(&registry, "libkernel", ALLOCATE_MAIN, args, &memory);
    assert_eq!(main(vec![PAGE, 0, 3, 0]), INVALID);
    assert_eq!(main(vec![PAGE + 1, 0, 3, OUT]), INVALID);
    assert_eq!(main(vec![0x10 * PAGE, 0, 3, OUT]), 0);
    assert_eq!(u64_at(&memory, 0), 0);
    // The PS4 form sees the PS5 form's allocation: one allocator.
    let ps4 = query(
        &registry,
        "libkernel",
        ALLOCATE,
        vec![0, SIZE, PAGE, 0, 0, OUT],
        &memory,
    );
    assert_eq!(ps4, 0);
    assert_eq!(u64_at(&memory, 0), 0x10 * PAGE);
    assert_eq!(main(vec![PAGE, 0x10_0000, 0, OUT]), 0);
    assert_eq!(u64_at(&memory, 0), 0x10_0000);
    // More than the direct memory left: EAGAIN, as the PS4 call answers.
    assert_eq!(main(vec![SIZE, 0, 0, OUT]), AGAIN);
}

/// With any type accepted, both allocation forms take types above the PS4's limit and the
/// query reports each one unchanged; the other checks stay, and without it type 11 is EINVAL.
#[test]
fn any_memory_type_is_accepted_and_read_back() {
    const QUERY: &str = "BHouLQzh0X0";
    let mut registry = Registry::default();
    let kernel = os::register_kernel(&mut registry, SIZE).expect("kernel");
    let memory = fixture_memory(0x20);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    let allocate = |kind| call(ALLOCATE, vec![0, SIZE, PAGE, 0, kind, OUT]);
    let main = |kind| call(ALLOCATE_MAIN, vec![PAGE, 0, kind, OUT]);
    assert_eq!((allocate(11), main(11)), (INVALID, INVALID));
    kernel.accept_any_direct_memory_type();
    for (page, kind) in [(0, 11), (2, 12), (4, u64::from(u32::MAX))] {
        assert_eq!((allocate(kind), main(kind)), (0, 0), "{kind:#x}");
        assert_eq!(call(QUERY, vec![page * PAGE, 0, OUT, 24]), 0);
        assert_eq!(u64_at(&memory, 0), page * PAGE);
        assert_eq!(u64_at(&memory, 8), (page + 2) * PAGE, "both forms' types");
        assert_eq!(u64_at(&memory, 16), kind);
    }
    let bad = |length, alignment| call(ALLOCATE, vec![0, SIZE, length, alignment, 11, OUT]);
    assert_eq!((bad(0, 0), bad(PAGE + 1, 0)), (INVALID, INVALID));
    assert_eq!(bad(PAGE, 0x1000), INVALID);
    assert_eq!(call(ALLOCATE, vec![0, SIZE, PAGE, 0, 11, 0]), INVALID);
}

#[test]
fn map2_checks_flags_and_alignment_before_mapping() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x20);
    assert_eq!(
        query(
            &registry,
            "libkernel",
            ALLOCATE_MAIN,
            vec![4 * PAGE, 0, 3, OUT],
            &memory
        ),
        0
    );
    let start = u64_at(&memory, 0);
    memory.lock().expect("memory")[..8].copy_from_slice(&0u64.to_le_bytes());
    let arguments = |flags: u64| vec![OUT, 2 * PAGE, 3, 3, flags, start];
    for (flags, alignment) in [(0x0100_0000, 0), (0, 0x2000), (0, 3 * PAGE), (0, 2 << 30)] {
        let (result, mapped) = map2(&registry, &memory, arguments(flags), alignment);
        assert_eq!(result, INVALID, "flags {flags:#x} alignment {alignment:#x}");
        assert!(mapped.is_empty());
    }
    // Bits above the low 32 of the flags are not looked at.
    let (result, mapped) = map2(&registry, &memory, arguments(1 << 40), 0x20_0000);
    assert_eq!(result, 0);
    assert_eq!(mapped, vec![(0, 2 * PAGE, start, 0x20_0000)]);
    assert_eq!(u64_at(&memory, 0), 0x9_0000_0000);
    // A physical range that was never allocated is refused by the shared map check.
    let mut unallocated = arguments(0);
    unallocated[5] = start + 0x100 * PAGE;
    let (result, mapped) = map2(&registry, &memory, unallocated, 0);
    assert_eq!(result, INVALID);
    assert!(mapped.is_empty());
}
