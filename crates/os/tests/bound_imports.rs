//! docs/09 P08a's mechanical gate: a bound import call builds no lookup key, so a registry that
//! keeps no history answers it without allocating. Opt-in (`PSXRS_LIFT_BENCH`, `--release`):
//! the registry's share of an import's round trip, looked up against bound.

#![allow(clippy::expect_used)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::time::Instant;

use os::{Args, Backend, BoundCall, Call, Registry, Value};

struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

// SAFETY: every call is passed to the system allocator unchanged; only a thread-local count
// is added, and that count allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        // SAFETY: the caller's layout, as `GlobalAlloc::alloc` requires.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the pointer came from `alloc` above with this layout.
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn allocations() -> u64 {
    ALLOCATIONS.with(Cell::get)
}

struct Registers;

impl Args for Registers {
    fn integer(&self, index: usize) -> Option<u64> {
        Some(index as u64)
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }
}

/// A registry the size of a title's (every NID a distinct entry), keeping no history, as a
/// continuing run's does.
fn registry() -> Registry {
    let mut registry = Registry::default();
    for index in 0..600 {
        let function = Arc::new(|args: &dyn Args| Ok(Value::Integer(args.integer(0).unwrap_or(0))));
        let nid = format!("nid{index:04}");
        // The measured cold call must also cover the synchronization diagnostic's name filter.
        let name = if index == 300 {
            "scePthreadMutexLock"
        } else {
            "fixture"
        };
        registry
            .register("libkernel", &nid, name, function)
            .expect("register");
    }
    registry.forget_calls().expect("forget");
    registry
}

fn looked_up(registry: &Registry, nid: &str) -> Result<Value, os::RegistryError> {
    registry.call(Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0,
        args: &Registers,
    })
}

fn bound_call() -> BoundCall<'static> {
    BoundCall {
        backend: Backend::Lift,
        thread: 1,
        caller: 0,
        args: &Registers,
    }
}

#[test]
fn a_bound_call_allocates_nothing_and_a_looked_up_one_builds_its_key() {
    let registry = registry();
    let import = registry.bind("libkernel", "nid0300");
    let before = allocations();
    for _ in 0..1_000 {
        assert_eq!(
            registry.call_bound(&import, bound_call()),
            Ok(Value::Integer(0))
        );
    }
    assert_eq!(allocations() - before, 0, "bound calls allocated");
    let before = allocations();
    looked_up(&registry, "nid0300").expect("call");
    assert_eq!(
        allocations() - before,
        2,
        "the module and NID strings of the key"
    );
    assert_eq!(registry.calls(), 1_001);
}

#[test]
fn the_registry_share_of_a_round_trip_when_enabled() {
    if std::env::var_os("PSXRS_LIFT_BENCH").is_none() {
        return;
    }
    const CALLS: u32 = 2_000_000;
    let registry = registry();
    let import = registry.bind("libkernel", "nid0300");
    for round in 0..3 {
        let started = Instant::now();
        for _ in 0..CALLS {
            looked_up(&registry, "nid0300").expect("call");
        }
        let looked = started.elapsed().as_nanos() as f64 / f64::from(CALLS);
        let started = Instant::now();
        for _ in 0..CALLS {
            registry.call_bound(&import, bound_call()).expect("call");
        }
        let bound = started.elapsed().as_nanos() as f64 / f64::from(CALLS);
        eprintln!("round {round}: looked up {looked:.1} ns a call, bound {bound:.1} ns a call");
    }
}
