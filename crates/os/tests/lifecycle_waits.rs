#![allow(clippy::expect_used)]
mod support;

use os::{Backend, Call, Registry, RegistryError, Value};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

fn call(
    registry: &Registry,
    module: &str,
    nid: &str,
    args: &QueryArgs,
) -> Result<Value, RegistryError> {
    registry.call(Call {
        backend: Backend::Lift,
        thread: 1,
        module,
        nid,
        caller: 0,
        args,
    })
}

fn cancels(registry: Registry, module: &'static str, nid: &'static str, args: QueryArgs) {
    let worker_registry = registry.clone();
    let (send, recv) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = send.send(call(&worker_registry, module, nid, &args));
    });
    assert!(
        matches!(
            recv.recv_timeout(Duration::from_millis(30)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ),
        "{nid} must still be blocked"
    );
    let start = Instant::now();
    registry.stop_lifecycle();
    let result = recv
        .recv_timeout(Duration::from_secs(2))
        .expect("cancel within two seconds");
    assert_eq!(
        result.expect_err("cancel, not a modeled return").kind,
        os::LIFECYCLE_STOP
    );
    worker.join().expect("worker joined");
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn every_sleep_cancels_and_normal_nanosleep_still_writes_zero_remainder() {
    for (library, nid, nanos) in [
        ("libkernel", "yS8U2TGCe1A", true),
        ("libScePosix", "yS8U2TGCe1A", true),
        ("libkernel", "QvsZxomvUHs", true),
        ("libkernel", "QcteRwbsnV0", false),
        ("libScePosix", "QcteRwbsnV0", false),
        ("libkernel", "1jfXLRVzisc", false),
        ("libkernel", "0wu33hunNdE", false),
        ("libScePosix", "0wu33hunNdE", false),
        ("libkernel", "-ZR+hG7aDHw", false),
    ] {
        let registry = fixture_registry();
        let memory = fixture_memory(64);
        memory.lock().expect("memory")[..8].copy_from_slice(&60i64.to_le_bytes());
        memory.lock().expect("memory")[16..32].fill(0xa5);
        let args = QueryArgs {
            integers: if nanos {
                vec![0x1000, 0x1010]
            } else {
                vec![60_000_000]
            },
            memory: Arc::clone(&memory),
        };
        cancels(registry.clone(), library, nid, args);
        assert_eq!(
            &memory.lock().expect("memory")[16..32],
            &[0xa5; 16],
            "cancellation must not pretend the sleep completed"
        );
        // A stop before the call also cannot lose its wake.
        let args = QueryArgs {
            integers: vec![0],
            memory: Arc::clone(&memory),
        };
        if !nanos {
            assert_eq!(
                call(&registry, library, nid, &args)
                    .expect_err("stopped")
                    .kind,
                os::LIFECYCLE_STOP
            );
        }
    }
    let registry = fixture_registry();
    let memory = fixture_memory(64);
    memory.lock().expect("memory")[8..16].copy_from_slice(&2_000_000i64.to_le_bytes());
    memory.lock().expect("memory")[16..32].fill(0xa5);
    let start = Instant::now();
    assert_eq!(
        query(
            &registry,
            "libkernel",
            "QvsZxomvUHs",
            vec![0x1000, 0x1010],
            &memory
        ),
        0
    );
    assert!(start.elapsed() >= Duration::from_millis(2));
    assert_eq!(&memory.lock().expect("memory")[16..32], &[0; 16]);
    for nid in ["0wu33hunNdE", "-ZR+hG7aDHw", "1jfXLRVzisc", "QcteRwbsnV0"] {
        assert_eq!(query(&registry, "libkernel", nid, vec![0], &memory), 0);
    }
}

#[test]
fn read_and_write_lock_waiters_cancel_without_changing_lock_semantics() {
    for nid in ["Ox9i0c7L5w0", "mqdNorrB+gI"] {
        let registry = fixture_registry();
        let memory = fixture_memory(64);
        assert_eq!(
            query(&registry, "libkernel", "6ULAa0fq4jA", vec![0x1000], &memory),
            0
        );
        assert_eq!(
            query(&registry, "libkernel", "mqdNorrB+gI", vec![0x1000], &memory),
            0
        );
        assert_eq!(
            query(&registry, "libkernel", "XD3mDeybCnk", vec![0x1000], &memory),
            0x8002_0010
        );
        cancels(
            registry,
            "libkernel",
            nid,
            QueryArgs {
                integers: vec![0x1000],
                memory,
            },
        );
    }
}

#[test]
fn an_unbounded_rudp_poll_cancels_at_lifecycle_end() {
    let registry = fixture_registry();
    let memory = fixture_memory(64);
    assert_eq!(
        query(
            &registry,
            "libSceRudp",
            "amuBfI-AQc4",
            vec![0x200000, 0x4000],
            &memory
        ),
        0
    );
    let poll = query(&registry, "libSceRudp", "MVbmLASjn5M", vec![1], &memory);
    cancels(
        registry,
        "libSceRudp",
        "M6ggviwXpLs",
        QueryArgs {
            integers: vec![poll, 0x1000, 1, u64::MAX],
            memory,
        },
    );
}

/// GTA VI's main thread waits on an event flag with no timeout while the window closes: the
/// lifecycle stop the close asks for breaks the wait, and a semaphore's the same.
#[test]
fn untimed_event_flag_and_semaphore_waits_cancel_at_lifecycle_end() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    memory.lock().expect("memory")[0x80..0x84].copy_from_slice(b"evf\0");
    let create = vec![0x1000, 0x1080, 0x20, 0, 0];
    assert_eq!(
        query(&registry, "libkernel", "BpFoboUJoZU", create, &memory),
        0
    );
    let flag = u64::from_le_bytes(memory.lock().expect("memory")[..8].try_into().expect("8"));
    let wait = vec![flag, 1, 0x21, 0, 0];
    cancels(
        registry.clone(),
        "libkernel",
        "JTvBflhYazQ",
        QueryArgs {
            integers: wait,
            memory: memory.clone(),
        },
    );
    let create = vec![0x1000, 0x1080, 0, 0, 1, 0];
    assert_eq!(
        query(&registry, "libkernel", "188x57JYp0g", create, &memory),
        0
    );
    let sema = u64::from_le_bytes(memory.lock().expect("memory")[..8].try_into().expect("8"));
    // The registry is stopped already: a new wait breaks at once.
    let wait = QueryArgs {
        integers: vec![sema, 1, 0],
        memory,
    };
    let error = registry.call(os::Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libkernel",
        nid: "Zxa0VhQVTsk",
        caller: 0,
        args: &wait,
    });
    assert_eq!(error.expect_err("stopped").kind, os::LIFECYCLE_STOP);
}
