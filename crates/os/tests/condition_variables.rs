#![allow(clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex, mpsc};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

#[derive(Clone)]
struct ThreadArgs {
    thread: u64,
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for ThreadArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        let start = usize::try_from(address - 0x1000)
            .map_err(|_| RegistryError::new("test memory", "read", "outside fixture"))?;
        let memory = self
            .memory
            .lock()
            .map_err(|_| RegistryError::new("test memory", "read", "lock poisoned"))?;
        let source = memory
            .get(start..start + output.len())
            .ok_or_else(|| RegistryError::new("test memory", "read", "outside fixture"))?;
        output.copy_from_slice(source);
        Ok(())
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        let start = usize::try_from(address - 0x1000)
            .map_err(|_| RegistryError::new("test memory", "write", "outside fixture"))?;
        let mut memory = self
            .memory
            .lock()
            .map_err(|_| RegistryError::new("test memory", "write", "lock poisoned"))?;
        let output = memory
            .get_mut(start..start + input.len())
            .ok_or_else(|| RegistryError::new("test memory", "write", "outside fixture"))?;
        output.copy_from_slice(input);
        Ok(())
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        if call == GuestCall::Current {
            Ok(GuestCallResult {
                thread: self.thread,
                value: 0,
            })
        } else {
            Err(RegistryError::new(
                "test guest call",
                "operation",
                "invalid",
            ))
        }
    }
}

#[test]
fn wait_atomically_releases_and_reacquires_mutex_after_signal() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let registry = Arc::new(registry);
    let memory = Arc::new(Mutex::new(vec![0; 32]));
    assert_eq!(
        call(&registry, &memory, 1, "cmo1RIYva9o", vec![0x1000, 0]),
        0
    );
    assert_eq!(
        call(&registry, &memory, 1, "2Tb92quprl0", vec![0x1008, 0]),
        0
    );

    let (ready_tx, ready_rx) = mpsc::channel();
    let worker_registry = Arc::clone(&registry);
    let worker_memory = Arc::clone(&memory);
    let worker = std::thread::spawn(move || {
        assert_eq!(
            call(
                &worker_registry,
                &worker_memory,
                2,
                "9UK1vLZQft4",
                vec![0x1000]
            ),
            0
        );
        ready_tx.send(()).expect("worker ready");
        assert_eq!(
            call(
                &worker_registry,
                &worker_memory,
                2,
                "WKAXJ4XBPQ4",
                vec![0x1008, 0x1000],
            ),
            0
        );
        call(
            &worker_registry,
            &worker_memory,
            2,
            "tn3VlD0hG60",
            vec![0x1000],
        )
    });
    ready_rx.recv().expect("worker locked mutex");

    assert_eq!(call(&registry, &memory, 1, "9UK1vLZQft4", vec![0x1000]), 0);
    assert_eq!(call(&registry, &memory, 1, "kDh-NfxgMtE", vec![0x1008]), 0);
    assert_eq!(call(&registry, &memory, 1, "tn3VlD0hG60", vec![0x1000]), 0);
    assert_eq!(worker.join().expect("worker join"), 0);
    assert_eq!(call(&registry, &memory, 1, "g+PZd2hiacg", vec![0x1008]), 0);
}

#[test]
fn wait_rejects_a_mutex_not_owned_by_the_caller() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let memory = Arc::new(Mutex::new(vec![0; 32]));
    assert_eq!(
        call(&registry, &memory, 1, "cmo1RIYva9o", vec![0x1000, 0]),
        0
    );
    assert_eq!(
        call(&registry, &memory, 1, "2Tb92quprl0", vec![0x1008, 0]),
        0
    );
    assert_eq!(
        call(&registry, &memory, 2, "WKAXJ4XBPQ4", vec![0x1008, 0x1000]),
        0x8002_0001
    );
}

fn call(
    registry: &Registry,
    memory: &Arc<Mutex<Vec<u8>>>,
    thread: u64,
    nid: &str,
    integers: Vec<u64>,
) -> u64 {
    match try_call(registry, memory, thread, nid, integers) {
        Ok(value) => value,
        Err(error) => panic!("condition call refused: {error}"),
    }
}

#[test]
fn lifecycle_stop_breaks_blocked_condition_and_mutex_waiters_by_name() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let registry = Arc::new(registry);
    let memory = Arc::new(Mutex::new(vec![0; 32]));
    assert_eq!(
        call(&registry, &memory, 1, "cmo1RIYva9o", vec![0x1000, 0]),
        0
    );
    assert_eq!(
        call(&registry, &memory, 1, "cmo1RIYva9o", vec![0x1010, 0]),
        0
    );
    assert_eq!(
        call(&registry, &memory, 1, "2Tb92quprl0", vec![0x1018, 0]),
        0
    );
    assert_eq!(call(&registry, &memory, 1, "9UK1vLZQft4", vec![0x1000]), 0);

    let cond_registry = Arc::clone(&registry);
    let cond_memory = Arc::clone(&memory);
    let cond_waiter = std::thread::spawn(move || {
        assert_eq!(
            call(&cond_registry, &cond_memory, 2, "9UK1vLZQft4", vec![0x1010]),
            0
        );
        try_call(
            &cond_registry,
            &cond_memory,
            2,
            "WKAXJ4XBPQ4",
            vec![0x1018, 0x1010],
        )
        .expect_err("lifecycle stop must break the condition waiter")
        .kind
    });
    let lock_registry = Arc::clone(&registry);
    let lock_memory = Arc::clone(&memory);
    let lock_waiter = std::thread::spawn(move || {
        try_call(&lock_registry, &lock_memory, 3, "9UK1vLZQft4", vec![0x1000])
            .expect_err("lifecycle stop must break the mutex waiter")
            .kind
    });

    std::thread::sleep(std::time::Duration::from_millis(200));
    registry.stop_lifecycle();
    assert_eq!(
        cond_waiter.join().expect("join condition waiter"),
        os::LIFECYCLE_STOP
    );
    assert_eq!(
        lock_waiter.join().expect("join mutex waiter"),
        os::LIFECYCLE_STOP
    );
    assert_eq!(call(&registry, &memory, 1, "tn3VlD0hG60", vec![0x1000]), 0);
    assert_eq!(call(&registry, &memory, 1, "9UK1vLZQft4", vec![0x1010]), 0);
}

fn try_call(
    registry: &Registry,
    memory: &Arc<Mutex<Vec<u8>>>,
    thread: u64,
    nid: &str,
    integers: Vec<u64>,
) -> Result<u64, RegistryError> {
    let args = ThreadArgs {
        thread,
        integers,
        memory: Arc::clone(memory),
    };
    let value = registry.call(Call {
        backend: Backend::Lift,
        thread,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &args,
    })?;
    match value {
        Value::Integer(value) => Ok(value),
        Value::Float(value) => Ok(value.to_bits()),
    }
}
