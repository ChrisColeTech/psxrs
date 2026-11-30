#![allow(clippy::expect_used)]

use std::sync::Mutex;

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

/// Arguments that record the guest calls an HLE function makes.
struct Recording {
    integers: Vec<u64>,
    calls: Mutex<Vec<GuestCall>>,
}

impl Args for Recording {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        self.calls.lock().expect("calls").push(call);
        Ok(GuestCallResult::default())
    }
}

fn register(
    registry: &Registry,
    nid: &str,
    entry: u64,
) -> (Result<Value, RegistryError>, Vec<GuestCall>) {
    let args = Recording {
        integers: vec![entry],
        calls: Mutex::new(Vec::new()),
    };
    let result = registry.call(Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &args,
    });
    (result, args.calls.into_inner().expect("calls"))
}

fn set_dtors(registry: &Registry, entry: u64) -> (Result<Value, RegistryError>, Vec<GuestCall>) {
    register(registry, "rNhWz+lvOMU", entry)
}

/// The atexit count and report hooks are recorded once each and hand nothing to the backend.
#[test]
fn the_atexit_diagnostic_hooks_are_recorded_once() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("registry");
    for nid in ["pB-yGZ2nQ9o", "WhCc1w3EhSI"] {
        assert!(register(&registry, nid, 0).0.is_err(), "{nid} null");
        let (result, calls) = register(&registry, nid, 0x1_4140_0900);
        assert_eq!(result.expect("registered"), Value::Integer(0));
        assert!(calls.is_empty(), "{nid}");
        assert!(
            register(&registry, nid, 0x1_4140_0a00).0.is_err(),
            "{nid} twice"
        );
    }
}

/// The callback is handed to the backend once as the thread-exit hook; null and a second
/// registration fail by name and register nothing.
#[test]
fn the_thread_destructor_callback_is_registered_once() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("registry");
    let (result, calls) = set_dtors(&registry, 0);
    assert!(result.is_err());
    assert!(calls.is_empty());
    let (result, calls) = set_dtors(&registry, 0x1_4140_0700);
    assert_eq!(result.expect("registered"), Value::Integer(0));
    assert_eq!(
        calls,
        vec![GuestCall::ThreadExitHook {
            entry: 0x1_4140_0700
        }]
    );
    let (result, calls) = set_dtors(&registry, 0x1_4140_0800);
    let error = result.expect_err("second registration");
    assert!(error.detail.contains("already registered"), "{error}");
    assert!(calls.is_empty());
}
