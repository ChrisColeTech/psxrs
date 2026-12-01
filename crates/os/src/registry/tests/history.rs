#![allow(clippy::expect_used)]

use std::sync::Arc;
use std::time::Instant;

use crate::{Args, Backend, Call, Registry, Value};

struct Arguments;

impl Args for Arguments {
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

fn registry() -> Registry {
    let mut registry = Registry::default();
    let function = Arc::new(|_: &dyn Args| Ok(Value::Integer(7)));
    registry
        .register("libFixture", "seven", "fixtureSeven", function)
        .expect("register");
    registry
}

fn call(registry: &Registry, nid: &str) -> Result<Value, crate::RegistryError> {
    registry.call(Call {
        backend: Backend::Lift,
        thread: 2,
        module: "libFixture",
        nid,
        caller: 0x1000,
        args: &Arguments,
    })
}

fn room(registry: &Registry) -> usize {
    registry.history.entries.lock().expect("lock").capacity()
}

/// A registry that forgets its calls has room for no entry after any number of them, answers
/// them the same and counts them; a failed call still gives its caller the whole error.
#[test]
fn a_registry_that_forgets_its_calls_does_not_grow() {
    const CALLS: u64 = 100_000;
    let kept = registry();
    for _ in 0..10 {
        call(&kept, "seven").expect("call");
    }
    assert_eq!(kept.trace().expect("trace").len(), 10);
    kept.forget_calls().expect("forget");
    assert_eq!(room(&kept), 0, "the ten entries' memory is given back");
    for _ in 0..CALLS {
        assert_eq!(call(&kept, "seven").expect("call"), Value::Integer(7));
    }
    let error = call(&kept, "eight").expect_err("not registered");
    assert!(error.to_string().contains("libFixture:eight"), "{error}");
    assert_eq!(room(&kept), 0, "{CALLS} calls took no memory");
    assert_eq!(kept.trace().expect("trace"), []);
    assert_eq!(kept.calls(), 10 + CALLS + 1);
}

/// Entries are numbered by their place, also after the trace was cleared.
#[test]
fn entries_are_numbered_from_a_clear() {
    let registry = registry();
    for _ in 0..2 {
        for _ in 0..3 {
            call(&registry, "seven").expect("call");
        }
        let trace = registry.trace().expect("trace");
        let numbers: Vec<_> = trace.iter().map(|entry| entry.sequence).collect();
        assert_eq!((numbers, registry.calls()), (vec![0, 1, 2], 3));
        registry.clear_trace().expect("clear");
    }
}

/// Opt-in (`PSXRS_CALL_COST=1`, release): what a call costs with its entry kept and without.
#[test]
fn what_a_call_costs() {
    if std::env::var_os("PSXRS_CALL_COST").is_none() {
        return;
    }
    const CALLS: u32 = 1_000_000;
    for round in 1..=3 {
        for forgets in [false, true] {
            let registry = registry();
            if forgets {
                registry.forget_calls().expect("forget");
            }
            let start = Instant::now();
            for _ in 0..CALLS {
                call(&registry, "seven").expect("call");
            }
            let cost = start.elapsed() / CALLS;
            println!("round {round}: forgets={forgets}: {cost:?} a call of {CALLS}");
        }
    }
}
