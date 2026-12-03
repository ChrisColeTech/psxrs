#![allow(clippy::expect_used)]
use super::{Retained, Retention, retire};
use crate::model::Error;
use std::sync::{Arc, Mutex};

type Events = Arc<Mutex<Vec<&'static str>>>;
struct Resource(Events);
impl Drop for Resource {
    fn drop(&mut self) {
        self.0.lock().expect("events").push("drop");
    }
}
fn failed(what: &str) -> Error {
    Error::Driver(what.into())
}
fn note(events: &Events, event: &'static str) {
    events.lock().expect("events").push(event);
}

#[test]
fn retirement_waits_then_queries_discards_releases_and_resets() {
    let events = Events::default();
    let retention = Retention::default();
    let resource = Retained::new(Resource(events.clone()), &retention);
    note(&events, "fence");
    let result = retire(
        &retention,
        resource,
        Ok(()),
        |_| {
            note(&events, "query");
            Ok(37)
        },
        || {
            note(&events, "discard");
            Ok(())
        },
        drop,
        || {
            note(&events, "reset");
            Ok(())
        },
    );
    assert_eq!(result.expect("count"), 37);
    assert_eq!(
        *events.lock().expect("events"),
        ["fence", "query", "discard", "drop", "reset"]
    );
}

#[test]
fn retirement_failed_wait_quarantines_draws_and_the_other_slot_resources() {
    let events = Events::default();
    let retention = Retention::default();
    let commands_and_targets = Retained::new(Resource(events.clone()), &retention);
    let draws = Retained::new(Resource(events.clone()), &retention);
    let result = retire(
        &retention,
        draws,
        Err(failed("wait failed")),
        |_| {
            note(&events, "query");
            Ok(())
        },
        || {
            note(&events, "discard");
            Ok(())
        },
        drop,
        || {
            note(&events, "reset");
            Ok(())
        },
    );
    assert!(
        result
            .expect_err("failure")
            .to_string()
            .contains("wait failed")
    );
    assert!(retention.check().is_err());
    drop(commands_and_targets);
    assert!(
        events.lock().expect("events").is_empty(),
        "no release, reset or second wait"
    );
}

#[test]
fn retirement_query_failure_still_releases_after_discard_and_returns_the_failure() {
    let events = Events::default();
    let retention = Retention::default();
    let draws = Retained::new(Resource(events.clone()), &retention);
    let result = retire(
        &retention,
        draws,
        Ok(()),
        |_| {
            note(&events, "query");
            Err::<(), _>(failed("query failed"))
        },
        || {
            note(&events, "discard");
            Ok(())
        },
        drop,
        || {
            note(&events, "reset");
            Ok(())
        },
    );
    assert!(
        result
            .expect_err("query failure")
            .to_string()
            .contains("query failed")
    );
    assert_eq!(
        *events.lock().expect("events"),
        ["query", "discard", "drop", "reset"]
    );
    assert!(
        retention.check().is_ok(),
        "completion was proven despite bad query result"
    );
}

#[test]
fn retirement_failed_recording_discard_cannot_release_or_reset() {
    let events = Events::default();
    let retention = Retention::default();
    let draws = Retained::new(Resource(events.clone()), &retention);
    let result = retire(
        &retention,
        draws,
        Ok(()),
        |_| Ok(()),
        || {
            note(&events, "discard failed");
            Err(failed("discard failed"))
        },
        drop,
        || {
            note(&events, "reset");
            Ok(())
        },
    );
    assert!(result.is_err());
    assert!(retention.check().is_err());
    assert_eq!(*events.lock().expect("events"), ["discard failed"]);
}

#[test]
fn retirement_reset_error_propagates_and_normal_owners_drop_once() {
    let events = Events::default();
    let retention = Retention::default();
    let draws = Retained::new(Resource(events.clone()), &retention);
    let result = retire(
        &retention,
        draws,
        Ok(()),
        |_| Ok(()),
        || Ok(()),
        drop,
        || Err(failed("reset failed")),
    );
    assert!(
        result
            .expect_err("reset failure")
            .to_string()
            .contains("reset failed")
    );
    assert_eq!(*events.lock().expect("events"), ["drop"]);
    drop(Retained::new(Resource(events.clone()), &retention));
    assert_eq!(*events.lock().expect("events"), ["drop", "drop"]);
}
