use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};

use super::execution_guest_calls::GuestCalls;
use super::execution_tls::Slot;
use crate::package::ThreadLocal;

struct Fixture {
    calls: GuestCalls,
    key: AtomicU64,
    hook_thread: AtomicU64,
    destructor_calls: AtomicU64,
}

thread_local! {
    static FIXTURE: RefCell<Option<&'static Fixture>> = const { RefCell::new(None) };
}

struct Arguments<'a> {
    fixture: &'a Fixture,
    values: Vec<u64>,
}

impl os::Args for Arguments<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.values.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), os::RegistryError> {
        assert_eq!(address, 1);
        let key = u32::from_le_bytes(bytes.try_into().expect("key bytes"));
        self.fixture.key.store(key as u64, Ordering::SeqCst);
        Ok(())
    }
    fn guest_call(&self, call: os::GuestCall) -> Result<os::GuestCallResult, os::RegistryError> {
        self.fixture.calls.call(call)
    }
}

fn query(fixture: &Fixture, nid: &str, values: Vec<u64>) -> os::Value {
    fixture
        .calls
        .inner
        .registry
        .call(os::Call {
            backend: os::Backend::Native,
            thread: GuestCalls::current().0,
            module: "libkernel",
            nid,
            caller: 0,
            args: &Arguments { fixture, values },
        })
        .expect("shared HLE")
}

extern "sysv64" fn worker(argument: u64) -> u64 {
    // SAFETY: the test owns the boxed fixture until the worker has joined/shut down.
    let fixture = unsafe { &*(argument as *const Fixture) };
    FIXTURE.with(|slot| *slot.borrow_mut() = Some(fixture));
    query(
        fixture,
        "+BzXYkqYeLE",
        vec![fixture.key.load(Ordering::SeqCst), argument],
    );
    42
}

extern "sysv64" fn hook() -> u64 {
    FIXTURE.with(|slot| {
        let fixture = slot.borrow().expect("worker context");
        fixture
            .hook_thread
            .store(GuestCalls::current().0, Ordering::SeqCst);
    });
    0
}

extern "sysv64" fn destructor(argument: u64) -> u64 {
    // SAFETY: the shared key stores the test-owned fixture, live through worker join.
    let fixture = unsafe { &*(argument as *const Fixture) };
    assert_eq!(
        fixture.hook_thread.load(Ordering::SeqCst),
        GuestCalls::current().0
    );
    fixture.destructor_calls.fetch_add(1, Ordering::SeqCst);
    // Re-arm on every pass: the shared four-pass limit must terminate this callback loop.
    query(
        fixture,
        "+BzXYkqYeLE",
        vec![fixture.key.load(Ordering::SeqCst), argument],
    );
    0
}

#[test]
fn native_finish_runs_hook_then_key_destructors_on_joined_and_detached_workers() {
    let slot = Slot::new().expect("slot");
    let mut registry = os::Registry::default();
    os::register_kernel_with(&mut registry, 1 << 30, os::silent_audio()).expect("kernel");
    let calls = GuestCalls::new(
        ThreadLocal {
            bytes: vec![0; 0x40],
            tcb_offset: 0,
            dtv: vec![0],
            dtv_present: vec![false],
        },
        slot.index(),
        registry,
    );
    calls.bind_current(1, 0x1000);
    let fixture = Box::new(Fixture {
        calls: calls.clone(),
        key: AtomicU64::new(0),
        hook_thread: AtomicU64::new(0),
        destructor_calls: AtomicU64::new(0),
    });
    query(
        &fixture,
        "geDaqgH9lTg",
        vec![1, destructor as *const () as u64],
    );
    calls
        .call(os::GuestCall::ThreadExitHook {
            entry: hook as *const () as u64,
        })
        .expect("hook");
    assert!(
        calls
            .call(os::GuestCall::ThreadExitHook { entry: 0 })
            .is_err()
    );
    assert!(
        calls
            .call(os::GuestCall::ThreadExitHook {
                entry: hook as *const () as u64
            })
            .is_err()
    );
    for detached in [false, true] {
        let spawned = calls
            .call(os::GuestCall::Spawn(os::GuestThreadContext {
                entry: worker as *const () as u64,
                argument: (&*fixture as *const Fixture) as u64,
                stack_size: 1 << 20,
                detached,
                priority: 700,
                name: "finish-test".to_owned(),
            }))
            .expect("spawn");
        if detached {
            calls.shutdown();
        } else {
            assert_eq!(
                calls
                    .call(os::GuestCall::Join {
                        thread: spawned.thread
                    })
                    .expect("join")
                    .value,
                42
            );
        }
        assert_eq!(fixture.hook_thread.load(Ordering::SeqCst), spawned.thread);
        calls.bind_current(spawned.thread, 0x1000);
        assert_eq!(
            query(
                &fixture,
                "eoht7mQOCmo",
                vec![fixture.key.load(Ordering::SeqCst)]
            ),
            os::Value::Integer(0)
        );
        calls.bind_current(1, 0x1000);
    }
    assert_eq!(fixture.destructor_calls.load(Ordering::SeqCst), 8);
    assert!(calls.inner.threads.lock().expect("threads").is_empty());
}
