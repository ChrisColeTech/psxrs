use super::*;

#[test]
fn dropped_target_and_failure_after_publication_never_join_on_ended() {
    let _mode = mode();
    for scenario in ["stop", "prefix", "target", "later"] {
        let thread = Arc::new(CommandThread::new().unwrap());
        let release = prefix(&thread);
        let worker = thread.clone();
        let fail = || Err(RegistryError::new("gpu", "fixture", "send failed"));
        thread
            .push(Box::new(move || {
                match scenario {
                    "stop" => worker.stop(),
                    "prefix" => return fail(),
                    _ => {}
                }
                Ok(())
            }))
            .unwrap();
        let sent = Sent::enqueue(&thread, move |answer| {
            if scenario == "target" {
                return fail();
            }
            answer.publish(None);
            Ok(())
        })
        .unwrap();
        if scenario == "later" {
            thread.push(Box::new(fail)).unwrap();
        }
        let queue = thread.clone();
        let coordinator = std::thread::spawn(move || {
            wait_for_watch(&queue);
            release.send(()).unwrap();
        });
        let line = proof(|| sent.sent(0), false);
        coordinator.join().unwrap();
        assert!(thread.drain().is_err());
        assert_eq!(field(&line, "unpublished"), u128::from(scenario != "later"));
        assert_eq!(field(&line, "drain_errors"), 1);
        assert_eq!(field(&line, "failed"), u128::from(scenario != "stop"));
        assert_eq!(field(&line, "stopped"), u128::from(scenario == "stop"));
        let dropped = matches!(scenario, "stop" | "prefix");
        assert_eq!(field(&line, "dropped_seen"), u128::from(dropped));
        assert_eq!(field(&line, "joined"), 0);
        assert_eq!(field(&line, "unmatched_ns"), field(&line, "drain_ns"));
        // Original ready semantics: no new queue failure check on a subsequent hit.
        assert_eq!(sent.sent(0).is_ok(), scenario == "later");
    }
}

fn poison<T>(lock: &Mutex<T>) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _held = lock.lock().unwrap();
        panic!("fixture");
    }));
}

#[test]
fn poisoned_publication_still_uses_drain_result_and_wait_still_refuses() {
    let _mode = mode();
    let thread = Arc::new(CommandThread::new().unwrap());
    let release = prefix(&thread);
    let sent = Sent::enqueue(&thread, |answer| {
        answer.publish(None);
        Ok(())
    })
    .unwrap();
    poison(&sent.done);
    release.send(()).unwrap();
    thread.drain().unwrap();
    let line = proof(|| sent.sent(0), true);
    for key in ["miss", "check_poison", "publication_poison", "unpublished"] {
        assert_eq!(field(&line, key), 1);
    }
    assert_eq!(field(&line, "joined"), 0);
    assert!(sent.wait(0).is_err());
}

#[test]
fn quiet_lock_and_queue_failures_stop_at_the_original_boundary() {
    let _mode = mode();
    let thread = Arc::new(CommandThread::new().unwrap());
    let sent = Sent::enqueue(&thread, |answer| {
        answer.publish(None);
        Ok(())
    })
    .unwrap();
    thread.drain().unwrap();
    let lock = Mutex::new(());
    poison(&lock);
    let quiet = || Err(Error::Driver("quiet".into()));
    let line = device(&sent, &lock, quiet, false);
    assert_eq!(field(&line, "quiet_errors"), 1);
    assert_eq!(field(&line, "drains"), 0);
    assert_eq!(field(&line, "lock_errors"), 0);
    let line = device(&sent, &lock, || Ok(()), false);
    assert_eq!(field(&line, "drains"), 1);
    assert_eq!(field(&line, "lock_errors"), 1);
    thread.poison_stopped_queue();
    let line = device(&sent, &lock, || Ok(()), false);
    assert_eq!(field(&line, "queue_poison"), 1);
    assert_eq!(field(&line, "drain_errors"), 1);
    assert_eq!(field(&line, "lock_errors"), 0);
    assert_eq!(field(&line, "snapshots"), 0);
}

#[test]
fn unobserved_proof_does_not_invent_a_ticket() {
    let _mode = mode();
    let thread = Arc::new(CommandThread::new().unwrap());
    let sent = Sent {
        thread,
        done: Mutex::new(None),
        trace: None,
    };
    let line = proof(|| sent.sent(0), true);
    assert_eq!(field(&line, "missing"), 1);
    assert_eq!(field(&line, "joined"), 0);
    assert_eq!(field(&line, "unmatched_ns"), field(&line, "drain_ns"));
}
