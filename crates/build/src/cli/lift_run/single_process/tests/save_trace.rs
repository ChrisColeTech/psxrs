use super::*;
use os::{Args, Backend};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

type Lines = Arc<Mutex<Vec<String>>>;

fn capture(setting: Option<&str>) -> (Trace, Lines) {
    let lines = Lines::default();
    let sink = lines.clone();
    let trace = Trace::configured(setting, move |s| sink.lock().unwrap().push(s.to_owned()));
    (trace, lines)
}

struct NoReads;

impl Args for NoReads {
    fn integer(&self, _: usize) -> Option<u64> {
        panic!("unexpected argument read")
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        panic!("unexpected vector read")
    }
    fn stack(&self, _: usize) -> Option<u64> {
        panic!("unexpected stack read")
    }
    fn read_memory(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        panic!("unexpected guest read")
    }
}

fn call() -> BoundCall<'static> {
    BoundCall {
        backend: Backend::Lift,
        thread: 7,
        caller: 0x1456,
        args: &NoReads,
    }
}

fn registry() -> Registry {
    let registry = Registry::default();
    registry.forget_calls().unwrap();
    registry
}

#[test]
fn exact_inventory_matches_registered_functions() {
    // Registration only; no app or save file is opened.
    let mut registry = registry();
    os::register_kernel_with(&mut registry, 1 << 30, os::silent_audio()).unwrap();
    let vfs = os::Vfs::new(Default::default());
    let folder = os::SaveFolder {
        root: Default::default(),
        title_id: "TEST".into(),
    };
    os::register_save_data(&mut registry, vfs, folder).unwrap();
    let implemented = registry.implemented();
    let mut pairs = std::collections::HashSet::new();
    for (library, nid, name) in OPS {
        assert!(pairs.insert((library, nid)));
        assert!(implemented.contains(&(library, nid, name)), "{name}");
    }
    assert_eq!(pairs.len(), 22);
}

#[test]
fn default_off_and_unrelated_bindings_do_not_trace_or_change_calls() {
    let mut registry = registry();
    let value = Value::Integer(0x809f0008);
    let pairs = [
        (SAVE, "0z45PIH+SNI"),
        (MESSAGE, "0z45PIH+SNI"),
        (SAVE, "other"),
    ];
    for (library, nid) in pairs {
        registry
            .register(library, nid, "test", Arc::new(move |_| Ok(value)))
            .unwrap();
    }
    for setting in [None, Some("0"), Some("true"), Some("01"), Some("1")] {
        let (trace, lines) = capture(setting);
        for (library, nid) in pairs {
            let import = registry.bind(library, nid);
            assert_eq!(trace.call(&registry, &import, call()), Ok(value));
        }
        trace.report();
        let lines = lines.lock().unwrap();
        if setting == Some("1") {
            assert_eq!(lines.len(), 2 + OPS.len() + 2);
            assert!(lines[1].contains("sceSaveDataMount2 attempt=1"));
            assert!(lines[2].contains("end=1 return=0x809f0008"));
        } else {
            assert!(lines.is_empty());
        }
    }
}

#[test]
fn attempt_is_visible_inside_handler_and_no_trace_lock_survives_dispatch() {
    let (trace, lines) = capture(Some("1"));
    let trace = Arc::new(trace);
    let check = trace.clone();
    let seen = lines.clone();
    let mut registry = registry();
    let fault = RegistryError::new("sceSaveDataDialogOpen", "private/path", "secret detail");
    let expected = fault.clone();
    registry
        .register(
            DIALOG,
            "4tPhsP6FpDI",
            "test",
            Arc::new(move |_| {
                assert!(check.0.as_ref().unwrap().try_lock().is_ok());
                let lines = seen.lock().unwrap();
                assert_eq!(lines.len(), 2);
                assert!(lines[1].contains("attempt=1 thread=7 caller=0x1456"));
                Err(fault.clone())
            }),
        )
        .unwrap();
    let import = registry.bind(DIALOG, "4tPhsP6FpDI");
    assert_eq!(trace.call(&registry, &import, call()), Err(expected));
    trace.report();
    let text = lines.lock().unwrap().concat();
    assert!(text.contains("sceSaveDataDialogOpen end=1 fault=\"sceSaveDataDialogOpen\""));
    assert!(text.contains("attempts=1 returns=0 faults=1"));
    for hidden in ["private/path", "secret detail", "args=", "stack="] {
        assert!(!text.contains(hidden));
    }
}

#[test]
fn overlapping_calls_pair_by_attempt_not_completion_order() {
    use std::sync::mpsc;
    use std::time::Duration;

    let limit = Duration::from_secs(5);
    let (inside, entered) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let (trace, lines) = capture(Some("1"));
    let mut registry = registry();
    let first = std::sync::atomic::AtomicBool::new(true);
    registry
        .register(
            SAVE,
            "0z45PIH+SNI",
            "test",
            Arc::new(move |_| {
                if first.swap(false, Relaxed) {
                    inside.send(()).unwrap();
                    gate.lock().unwrap().recv_timeout(limit).unwrap();
                    return Ok(Value::Integer(0));
                }
                Ok(Value::Integer(0x809f0003))
            }),
        )
        .unwrap();
    let import = registry.bind(SAVE, "0z45PIH+SNI");
    std::thread::scope(|scope| {
        let pending = scope.spawn(|| trace.call(&registry, &import, call()));
        entered.recv_timeout(limit).unwrap();
        let second = BoundCall {
            thread: 8,
            ..call()
        };
        assert_eq!(
            trace.call(&registry, &import, second),
            Ok(Value::Integer(0x809f0003))
        );
        release.send(()).unwrap();
        assert_eq!(pending.join().unwrap(), Ok(Value::Integer(0)));
    });
    trace.report();
    let lines = lines.lock().unwrap();
    assert!(lines[1].contains("attempt=1 thread=7"));
    assert!(lines[2].contains("attempt=2 thread=8"));
    assert!(lines[3].contains("end=2 return=0x809f0003"));
    assert!(lines[4].contains("end=1 return=0x0"));
    assert!(
        lines
            .concat()
            .contains("sceSaveDataMount2 summary attempts=2 returns=2 faults=0")
    );
}

#[test]
fn polling_cannot_hide_a_late_fault_or_a_different_save() {
    let (trace, lines) = capture(Some("1"));
    let mut registry = registry();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    registry
        .register(
            DIALOG,
            "KK3Bdg1RWK0",
            "test",
            Arc::new(move |_| {
                if counter.fetch_add(1, Relaxed) < 1000 {
                    Ok(Value::Integer(1))
                } else {
                    Err(RegistryError::new("late", "", ""))
                }
            }),
        )
        .unwrap();
    registry
        .register(
            SAVE,
            "BMR4F-Uek3E",
            "test",
            Arc::new(|_| Ok(Value::Integer(0))),
        )
        .unwrap();
    let status = registry.bind(DIALOG, "KK3Bdg1RWK0");
    for i in 0..1002 {
        assert_eq!(trace.call(&registry, &status, call()).is_ok(), i < 1000);
    }
    assert_eq!(calls.load(Relaxed), 1002);
    let unmount = registry.bind(SAVE, "BMR4F-Uek3E");
    assert_eq!(
        trace.call(&registry, &unmount, call()),
        Ok(Value::Integer(0))
    );
    trace.report();
    let lines = lines.lock().unwrap();
    assert_eq!(lines.len(), 2 + OPS.len() + 2 * DETAIL as usize + 1 + 2);
    let text = lines.concat();
    assert!(text.contains("end=1001 fault=\"late\""));
    assert!(!text.contains("end=1002"));
    assert!(text.contains("sceSaveDataUmount attempt=1"));
    assert!(
        text.contains("attempts=1002 returns=1000 faults=2 omitted_attempts=998 omitted_ends=997")
    );
    assert!(text.contains("sceSaveDataMount2 summary attempts=0 returns=0 faults=0"));
    assert!(lines.last().unwrap().ends_with("snapshot-end\n"));
    let stamps = lines.iter().map(|line| {
        let us = line.strip_prefix("save-trace us=").unwrap();
        us.split_once(' ').unwrap().0.parse::<u128>().unwrap()
    });
    assert!(stamps.is_sorted());
}
