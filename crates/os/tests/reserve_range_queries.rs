#![allow(clippy::expect_used)]

//! `sceKernelReserveVirtualRange`: its checks, a placed range, a fixed one, and overlaps.

use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

const RESERVE: &str = "7oxv3PPCumo";
const INVALID: u64 = 0x8002_0016;
const NO_MEMORY: u64 = 0x8002_000c;
const FAULT: u64 = 0x8002_000e;
const PAGE: u64 = 0x4000;
const FIXED: u64 = 0x10;
const NO_OVERWRITE: u64 = 0x80;
/// Where `*inout` lives in the fixture's 16 bytes of memory.
const INOUT: u64 = 0x1000;
/// Where the fixture backend places a range without an address.
const PLACED: u64 = 0x8_0000_0000;

#[derive(Default)]
struct Backend5 {
    inout: Mutex<u64>,
    /// Every `reserve_memory` call: hint, size, alignment, check.
    reserves: Mutex<Vec<(u64, u64, u64, bool)>>,
    unmaps: Mutex<Vec<(u64, u64)>>,
    /// The answer a fixed reserve with `check` gets (a committed page there).
    committed: bool,
}

struct Arguments<'a>(&'a Backend5, [u64; 4]);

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
        if address != INOUT {
            return Err(RegistryError::new("test", "read", "unmapped"));
        }
        bytes.copy_from_slice(&self.0.inout.lock().expect("inout").to_le_bytes());
        Ok(())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        assert_eq!(address, INOUT);
        *self.0.inout.lock().expect("inout") = u64::from_le_bytes(bytes.try_into().expect("8"));
        Ok(())
    }
    fn reserve_memory(
        &self,
        hint: u64,
        size: u64,
        align: u64,
        check: bool,
    ) -> Result<u64, RegistryError> {
        self.0
            .reserves
            .lock()
            .expect("reserves")
            .push((hint, size, align, check));
        Ok(match hint {
            0 => PLACED,
            _ if check && self.0.committed => 0,
            _ => hint,
        })
    }
    fn unmap_memory(&self, address: u64, size: u64) -> Result<(), RegistryError> {
        self.0.unmaps.lock().expect("unmaps").push((address, size));
        Ok(())
    }
}

fn registry() -> Registry {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    registry
}

fn call(registry: &Registry, backend: &Backend5, hint: u64, args: [u64; 4]) -> u64 {
    *backend.inout.lock().expect("inout") = hint;
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid: RESERVE,
        caller: 0x4000,
        args: &Arguments(backend, args),
    };
    match registry.call(call).expect("reserve") {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

#[test]
fn bad_arguments_are_refused_before_anything_is_reserved() {
    let (registry, backend) = (registry(), Backend5::default());
    assert_eq!(call(&registry, &backend, 0, [0, PAGE, 0, 0]), INVALID);
    assert_eq!(call(&registry, &backend, 0, [INOUT, 0, 0, 0]), INVALID);
    assert_eq!(
        call(&registry, &backend, 0, [INOUT, PAGE + 1, 0, 0]),
        INVALID
    );
    assert_eq!(
        call(&registry, &backend, 0, [INOUT, PAGE, 0, 3 * 0x1000]),
        INVALID
    );
    assert_eq!(
        call(&registry, &backend, 0, [INOUT, PAGE, FIXED, 0]),
        INVALID
    );
    assert_eq!(
        call(&registry, &backend, PAGE + 0x10, [INOUT, PAGE, FIXED, 0]),
        INVALID
    );
    assert_eq!(call(&registry, &backend, 0, [0x2000, PAGE, 0, 0]), FAULT);
    assert!(backend.reserves.lock().expect("reserves").is_empty());
}

/// Without `MAP_FIXED` the hint is not kept and the backend places the range, page-aligned.
#[test]
fn a_range_without_fixed_goes_where_the_backend_places_it() {
    let (registry, backend) = (registry(), Backend5::default());
    assert_eq!(
        call(&registry, &backend, 0x7_0000_0000, [INOUT, 64 * PAGE, 0, 0]),
        0
    );
    assert_eq!(*backend.inout.lock().expect("inout"), PLACED);
    let reserves = backend.reserves.lock().expect("reserves").clone();
    assert_eq!(reserves, [(0, 64 * PAGE, PAGE, false)]);
    assert!(backend.unmaps.lock().expect("unmaps").is_empty());
}

/// A fixed range replaces what was mapped there; with `MAP_NO_OVERWRITE` it is refused over a
/// committed page or an earlier reservation instead.
#[test]
fn fixed_ranges_replace_or_refuse() {
    let (registry, backend) = (registry(), Backend5::default());
    let at = 0x10_0000_0000;
    assert_eq!(
        call(&registry, &backend, at, [INOUT, 4 * PAGE, FIXED, 1 << 20]),
        0
    );
    assert_eq!(*backend.inout.lock().expect("inout"), at);
    assert_eq!(*backend.unmaps.lock().expect("unmaps"), [(at, 4 * PAGE)]);
    let keep = FIXED | NO_OVERWRITE;
    assert_eq!(
        call(
            &registry,
            &backend,
            at + 3 * PAGE,
            [INOUT, 2 * PAGE, keep, 0]
        ),
        NO_MEMORY
    );
    assert_eq!(
        call(
            &registry,
            &backend,
            at + 4 * PAGE,
            [INOUT, 2 * PAGE, keep, 0]
        ),
        0
    );
    let last = *backend
        .reserves
        .lock()
        .expect("reserves")
        .last()
        .expect("one");
    assert_eq!(last, (at + 4 * PAGE, 2 * PAGE, PAGE, true));
    assert_eq!(backend.unmaps.lock().expect("unmaps").len(), 1);
    let committed = Backend5 {
        committed: true,
        ..Backend5::default()
    };
    assert_eq!(
        call(&registry, &committed, at, [INOUT, PAGE, keep, 0]),
        NO_MEMORY
    );
}
