//! `scePthreadOnce` when its function's call fails, as the runner answers for one that halts:
//! the caller gets the error, so the run stops by name. The control is not done, the threads that
//! waited for it are woken, and the next of them calls the function itself.
#![allow(clippy::expect_used)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

const ONCE: &str = "14bOACANTBo";
const LIMIT: Duration = Duration::from_secs(20);

struct Title {
    registry: Registry,
    calls: AtomicU64,
    /// The first call says that it runs, and then fails when told to.
    first: Mutex<(Sender<()>, Receiver<()>)>,
}

struct Caller(Arc<Title>, u64);

impl Args for Caller {
    fn integer(&self, index: usize) -> Option<u64> {
        [0x1010, 0x5000].get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        match call {
            GuestCall::Current => Ok(GuestCallResult {
                thread: self.1,
                value: 0,
            }),
            GuestCall::Invoke { entry: 0x5000, .. } => {
                if self.0.calls.fetch_add(1, Ordering::SeqCst) > 0 {
                    return Ok(GuestCallResult::default());
                }
                let first = self.0.first.lock().expect("first");
                first.0.send(()).expect("running");
                first.1.recv_timeout(LIMIT).expect("told to fail");
                Err(RegistryError::new("lift protocol", "guest call", "ERROR"))
            }
            other => Err(RegistryError::new(
                "test",
                "guest call",
                format!("{other:?}"),
            )),
        }
    }
}

fn once(title: &Arc<Title>, thread: u64) -> Result<Value, RegistryError> {
    title.registry.call(Call {
        backend: Backend::Lift,
        thread,
        module: "libkernel",
        nid: ONCE,
        caller: 0,
        args: &Caller(Arc::clone(title), thread),
    })
}

#[test]
fn a_once_function_that_fails_is_not_done_and_no_waiter_waits_for_ever() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("registry");
    let (running, started) = channel();
    let (fail, failing) = channel();
    let title = Arc::new(Title {
        registry,
        calls: AtomicU64::new(0),
        first: Mutex::new((running, failing)),
    });
    let (send, answers) = channel();
    let first = {
        let (title, send) = (Arc::clone(&title), send.clone());
        std::thread::spawn(move || send.send((1, once(&title, 1))))
    };
    started.recv_timeout(LIMIT).expect("the function runs");
    let waiters: Vec<_> = (2..5)
        .map(|thread| {
            let (title, send) = (Arc::clone(&title), send.clone());
            std::thread::spawn(move || send.send((thread, once(&title, thread))))
        })
        .collect();
    assert!(
        answers.recv_timeout(Duration::from_millis(300)).is_err(),
        "a waiter went on while the function ran"
    );
    fail.send(()).expect("fail");
    let mut results = Vec::new();
    for _ in 0..4 {
        results.push(answers.recv_timeout(LIMIT).expect("no wait for ever"));
    }
    results.sort_by_key(|(thread, _)| *thread);
    let error = results[0].1.clone().expect_err("the first call's error");
    assert!(error.to_string().contains("guest call"), "{error}");
    for (thread, result) in &results[1..] {
        assert_eq!(result, &Ok(Value::Integer(0)), "thread {thread}");
    }
    // one waiter called it again, as it was not done; the others then found it done
    assert_eq!(title.calls.load(Ordering::SeqCst), 2);
    first.join().expect("first").expect("sent");
    for waiter in waiters {
        waiter.join().expect("waiter").expect("sent");
    }
}
