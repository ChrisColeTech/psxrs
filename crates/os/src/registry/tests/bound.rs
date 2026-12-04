#![allow(clippy::expect_used)]

use std::sync::Arc;

use crate::{Args, Backend, BoundCall, Call, Registry, RegistryError, Value};

/// Arguments in registers only, as the lift's request carries them.
struct Registers([u64; 6]);

impl Args for Registers {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }
}

/// Registers, vectors, stack words and readable memory, as a native exception context has.
struct Context {
    registers: [u64; 6],
    xmm: [u128; 8],
    stack: [u64; 4],
}

impl Args for Context {
    fn integer(&self, index: usize) -> Option<u64> {
        self.registers.get(index).copied()
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        self.xmm.get(index).copied()
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(address as u8);
        Ok(())
    }
}

/// Every kind of entry a call can meet: implemented (reading every argument source), one that
/// fails, a refusal trap, a wrapped one, and (by name only) an unknown import.
fn registry() -> Registry {
    let mut registry = Registry::default();
    let reads = Arc::new(|args: &dyn Args| {
        let mut byte = [0];
        let memory = args.read_memory(args.integer(1).unwrap_or(0), &mut byte);
        let vector = args.xmm(0).unwrap_or(0) as u64;
        let stacked = args.stack(0).unwrap_or(0);
        let sum = args.integer(0).unwrap_or(0) + vector + stacked + u64::from(byte[0]);
        match memory {
            Ok(()) => Ok(Value::Integer(sum)),
            Err(_) => Ok(Value::Float(sum as f64)),
        }
    });
    registry
        .register_with_arity("libFixture", "reads", "fixtureReads", 3, reads)
        .expect("register");
    let fails = Arc::new(|_: &dyn Args| Err(RegistryError::new("Fixture", "fails", "always")));
    registry
        .register("libFixture", "fails", "fixtureFails", fails)
        .expect("register");
    registry
        .register_unimplemented("libFixture", "trap", "fixtureTrap")
        .expect("register");
    let one = Arc::new(|_: &dyn Args| Ok(Value::Integer(1)));
    registry
        .register("libFixture", "wrapped", "fixtureWrapped", one)
        .expect("register");
    let wrapped = registry.wrap("libFixture", "wrapped", |inner| {
        Arc::new(move |args| match inner(args)? {
            Value::Integer(value) => Ok(Value::Integer(value + 40)),
            other => Ok(other),
        })
    });
    assert!(wrapped);
    registry
}

const NIDS: [&str; 5] = ["reads", "fails", "trap", "wrapped", "unknown"];

fn adapters() -> [(Backend, Box<dyn Args>); 2] {
    let context = Context {
        registers: [5, 0x21, 0, 0, 0, 0],
        xmm: [0x300, 0, 0, 0, 0, 0, 0, 0],
        stack: [0x4000, 0, 0, 0],
    };
    [
        (Backend::Lift, Box::new(Registers([5, 0x21, 0, 0, 0, 0]))),
        (Backend::Native, Box::new(context)),
    ]
}

/// A bound call and a looked-up one answer the same and leave the same history, for every kind
/// of entry and through both backends' argument shapes.
#[test]
fn a_bound_call_answers_and_records_as_a_looked_up_one() {
    let (looked_up, bound) = (registry(), registry());
    let imports: Vec<_> = NIDS
        .iter()
        .map(|nid| bound.bind("libFixture", nid))
        .collect();
    assert_eq!(
        imports
            .iter()
            .map(|one| one.registered())
            .collect::<Vec<_>>(),
        [true, true, true, true, false]
    );
    for (backend, args) in adapters() {
        for (nid, import) in NIDS.iter().zip(&imports) {
            let expected = looked_up.call(Call {
                backend,
                thread: 3,
                module: "libFixture",
                nid,
                caller: 0x1234,
                args: args.as_ref(),
            });
            let call = BoundCall {
                backend,
                thread: 3,
                caller: 0x1234,
                args: args.as_ref(),
            };
            assert_eq!(bound.call_bound(import, call), expected, "{nid}");
        }
    }
    let (expected, found) = (
        looked_up.trace().expect("trace"),
        bound.trace().expect("trace"),
    );
    assert_eq!(found.len(), NIDS.len() * 2);
    assert_eq!(found, expected);
    assert!(found.iter().zip(&expected).all(|(a, b)| a.semantic_eq(b)));
    assert_eq!(bound.calls(), looked_up.calls());
}

/// The answers themselves, so that equal histories are not two equal mistakes.
#[test]
fn the_fixture_answers_are_the_modelled_ones() {
    let registry = registry();
    let [(_, lift), (_, native)] = adapters();
    let answer = |nid: &str, args: &dyn Args| {
        let call = BoundCall {
            backend: Backend::Lift,
            thread: 1,
            caller: 0,
            args,
        };
        registry.call_bound(&registry.bind("libFixture", nid), call)
    };
    assert_eq!(answer("reads", lift.as_ref()), Ok(Value::Float(5.0)));
    assert_eq!(
        answer("reads", native.as_ref()),
        Ok(Value::Integer(5 + 0x300 + 0x4000 + 0x21))
    );
    assert_eq!(answer("wrapped", lift.as_ref()), Ok(Value::Integer(41)));
    let unknown = answer("unknown", lift.as_ref()).expect_err("refused");
    assert_eq!(unknown.kind, "unknown import");
    assert_eq!(
        answer("trap", lift.as_ref()).expect_err("refused").kind,
        "Unimplemented"
    );
}
