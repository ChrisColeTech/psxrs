use super::*;
use crate::constants::dispatch_cost::PROGRAM_PATHS;
use crate::services::measured::dispatch_cost::{Path, path, program};
use crate::services::measured::{Span, measuring_alone, spent};

fn ready() -> Arc<Sent> {
    let thread = Arc::new(CommandThread::new().unwrap());
    let sent = Sent::enqueue(&thread, |answer| {
        answer.publish(None);
        Ok(())
    })
    .unwrap();
    thread.drain().unwrap();
    sent
}

#[test]
fn running_target_is_the_snapshot_and_earlier_work_is_not_charged() {
    let _mode = mode();
    let thread = Arc::new(CommandThread::new().unwrap());
    let (started, gate) = mpsc::channel();
    let worker = thread.clone();
    let sent = Sent::enqueue(&thread, move |answer| {
        started.send(()).unwrap();
        wait_for_watch(&worker);
        answer.publish(None);
        Ok(())
    })
    .unwrap();
    gate.recv_timeout(LIMIT).unwrap();
    let line = proof(|| sent.sent(0), true);
    assert_eq!(field(&line, "joined"), 1);
    assert_eq!(field(&line, "target_ends"), 1);
    assert_eq!(field(&line, "snapshot_ends"), 1);
    assert_eq!(
        sum(&line, "ahead later_queued prefix_ns later_ns unknown_ns"),
        0
    );
}

fn exercise(sent: &Sent, hash: u64) {
    packet(DISPATCH_DIRECT, &[1; 3], || {
        program(hash);
        path(Path::Lane);
        sent.sent(0)?; // not inside resolve.sent
        {
            let _scope = scope(Part::Before);
            let mut parent = before::Probe::start();
            parent.checked(true, true);
            parent.sent(true);
            let quiet = || {
                spent(Span::WaveSettles, || sent.sent(0))?;
                Ok(())
            };
            let probe = Probe::new(&sent.trace, false);
            acquire(&sent.thread, &Mutex::new(()), quiet, probe).map(drop)?;
            parent.device(true);
        }
        let _scope = scope(Part::Resolve);
        let mut lane = resolve::Lane::start();
        lane.next(resolve::Step::Land);
        resolve::sent(|| sent.sent(0))
    })
    .unwrap();
}

#[test]
fn same_keys_per_field_spill_two_submits_and_reset_without_nested_charges() {
    let _mode = mode();
    let sent = ready();
    for start in [0, PROGRAM_PATHS] {
        let _submit = submit();
        for i in start..start + PROGRAM_PATHS + 1 {
            exercise(&sent, i as u64);
        }
        if start == 0 {
            assert_eq!(field(&check(&take_measures(), "device"), "calls"), 0);
        }
    }
    let lines = take_measures();
    for (source, parent, ns) in [
        ("device", "dispatch-before v=1 ", "device_ns"),
        ("sent", "dispatch-resolve v=1 ", "sent_ns"),
    ] {
        let total = check(&lines, source);
        let prefix = format!("recorder-cost v=1 source={source} ");
        let rows: Vec<_> = lines.iter().filter(|s| s.starts_with(&prefix)).collect();
        assert_eq!(rows.len(), PROGRAM_PATHS + 2);
        let old = lines.iter().filter(|s| s.starts_with(parent));
        for (child, old) in rows.iter().zip(old) {
            let identity = old
                .strip_prefix(parent)
                .unwrap()
                .split(" calls=")
                .next()
                .unwrap();
            let name = identity.split(" resolve_ns=").next().unwrap();
            assert!(child.starts_with(&format!("{prefix}{name} ")));
            assert_eq!(field(child, "parent_ns"), field(old, ns));
        }
        let last = rows.last().unwrap();
        assert!(last.contains("program=overflow"));
        assert_eq!(field(last, "calls"), PROGRAM_PATHS as u128 + 2);
        let calls = 2 * (PROGRAM_PATHS as u128 + 1);
        assert_eq!(field(&total, "calls"), calls);
        assert_eq!(field(&total, "parents"), calls);
        if source == "device" {
            assert_eq!(field(&total, "excluded"), calls);
            assert_eq!(field(&total, "quiet_ns"), 0);
            assert_eq!(field(&total, "joined"), calls);
        } else {
            assert_eq!(field(&total, "ready"), calls);
            assert_eq!(field(&total, "repeated"), calls - 1);
        }
        for word in total.split_whitespace().skip(4) {
            let key = word.split_once('=').unwrap().0;
            let sum: u128 = rows[1..].iter().map(|line| field(line, key)).sum();
            assert_eq!(sum, field(&total, key), "{key}");
        }
    }
    let reset = take_measures();
    for source in ["device", "sent"] {
        assert_eq!(field(&check(&reset, source), "calls"), 0);
    }
}

#[test]
fn process_switch_witness() {
    let _guard = measuring_alone();
    let on = |key| std::env::var(key).as_deref() == Ok("1");
    let dispatch = on("PSXRS_DIAG_DISPATCH_COST");
    let enabled = dispatch && on("PSXRS_DIAG_RECORDER_COST");
    let sent = ready();
    assert_eq!(sent.trace.is_some(), enabled);
    {
        let _submit = submit();
        exercise(&sent, 11);
    }
    let lines = take_measures();
    let has = |name: &str| lines.iter().any(|s| s.starts_with(name));
    assert_eq!(has("dispatch-resolve "), dispatch);
    assert_eq!(has("recorder-cost "), enabled);
    if enabled {
        assert_eq!(field(&check(&lines, "sent"), "ready"), 1);
        assert_eq!(field(&check(&lines, "device"), "joined"), 1);
    }
}

#[test]
fn both_environment_switches_must_be_exactly_one() {
    use std::process::Command;
    let module = module_path!().split_once("::").unwrap().1;
    for (parent, child) in [
        (None, Some("1")),
        (Some("1"), None),
        (Some("1"), Some("true")),
        (Some("1"), Some("0")),
        (Some("1"), Some("1")),
    ] {
        let mut command = Command::new(std::env::current_exe().unwrap());
        for (name, value) in [
            ("PSXRS_DIAG_DISPATCH_COST", parent),
            ("PSXRS_DIAG_RECORDER_COST", child),
        ] {
            command.env_remove(name);
            if let Some(value) = value {
                command.env(name, value);
            }
        }
        let process = command
            .arg("--exact")
            .arg(format!("{module}::process_switch_witness"))
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        println!(
            "dispatch={parent:?} recorder={child:?} pid={}",
            process.id()
        );
        let output = process.wait_with_output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(
            output.status.success() && text.contains("1 passed;"),
            "{text}"
        );
    }
}
