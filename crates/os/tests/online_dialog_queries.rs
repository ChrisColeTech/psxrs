#![allow(clippy::expect_used)]

//! The invitation and commerce dialog libraries: their starts, ends, statuses and results. The
//! first shares the dialog service with the message dialog, and the second does not use it.

#[allow(dead_code)]
mod support;

use os::{Backend, Call, Registry};
use support::{QueryArgs, fixture_memory, fixture_registry};

const INVITATION: &str = "libSceInvitationDialog";
const COMMERCE: &str = "libSceNpCommerce";
/// Initialize, terminate, update status, and the results.
const INVITATION_CALLS: [&str; 5] = [
    "XvA5KS56wcs",
    "B6HVJtDYxEE",
    "9+g9iOq+7kg",
    "8XKR6wa64iQ",
    "WuuUhuKOxwQ",
];
const COMMERCE_CALLS: [&str; 4] = ["0aR2aWmQal4", "m-I92Ab50W8", "LR5cwFMMCVE", "r42bWcQbtZY"];
const MSG_INITIALIZE: &str = "lDqxaY1UbEo";
const MSG_TERMINATE: &str = "ePw-kqZmelo";
const NOT_INITIALIZED: u64 = 0x80b8_0003;
const ALREADY_INITIALIZED: u64 = 0x80b8_0004;
const NOT_FINISHED: u64 = 0x80b8_0005;
const BUSY: u64 = 0x80b8_0008;

/// The call's answer, or what it stops with. It writes nothing to its output.
fn ask(registry: &Registry, module: &str, nid: &str, output: u64) -> Result<u64, String> {
    let memory = fixture_memory(0x40);
    let before = memory.lock().expect("memory").clone();
    let args = QueryArgs {
        integers: vec![output],
        memory: memory.clone(),
    };
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module,
        nid,
        caller: 0x4000,
        args: &args,
    };
    let answer = registry.call(call);
    assert_eq!(*memory.lock().expect("memory"), before, "{module} {nid}");
    match answer {
        Ok(os::Value::Integer(value)) => Ok(value),
        Ok(os::Value::Float(_)) => Err("a float".to_owned()),
        Err(error) => Err(error.to_string()),
    }
}

#[test]
fn the_invitation_library_holds_the_dialog_service_between_start_and_end() {
    let registry = fixture_registry();
    let [initialize, terminate, update, result, result_a] = INVITATION_CALLS;
    let call = |nid: &str| ask(&registry, INVITATION, nid, 0x1000);
    let message = |nid: &str| ask(&registry, "libSceMsgDialog", nid, 0);
    assert_eq!(call(initialize), Ok(0x80b8_0001), "no dialog service");
    assert_eq!(
        ask(&registry, "libSceCommonDialog", "uoUpLGNkygk", 0),
        Ok(0)
    );
    assert_eq!(call(update), Ok(0));
    for nid in [terminate, result, result_a] {
        assert_eq!(call(nid), Ok(NOT_INITIALIZED), "{nid}");
    }
    assert_eq!(message(MSG_INITIALIZE), Ok(0));
    assert_eq!(call(initialize), Ok(BUSY), "the message dialog holds it");
    assert_eq!(call(update), Ok(0));
    assert_eq!(message(MSG_TERMINATE), Ok(0));

    assert_eq!(call(initialize), Ok(0));
    assert_eq!(call(initialize), Ok(ALREADY_INITIALIZED));
    assert_eq!(message(MSG_INITIALIZE), Ok(BUSY));
    assert_eq!(call(update), Ok(1));
    for nid in [result, result_a] {
        assert_eq!(call(nid), Ok(NOT_FINISHED), "{nid}");
        assert_eq!(ask(&registry, INVITATION, nid, 0), Ok(NOT_FINISHED));
    }
    assert_eq!(call(terminate), Ok(0));
    assert_eq!(call(update), Ok(0));
    assert_eq!(call(terminate), Ok(NOT_INITIALIZED));
    assert_eq!(message(MSG_INITIALIZE), Ok(0), "the service is free");
}

#[test]
fn the_commerce_library_does_without_the_dialog_service() {
    let registry = fixture_registry();
    let [initialize, terminate, update, result] = COMMERCE_CALLS;
    let call = |nid: &str| ask(&registry, COMMERCE, nid, 0x1000);
    assert_eq!(call(update), Ok(0));
    assert_eq!(call(terminate), Ok(NOT_INITIALIZED));
    for output in [0, 0x1000] {
        let error = ask(&registry, COMMERCE, result, output).expect_err("before a start");
        assert!(error.contains("sceNpCommerceDialogGetResult"), "{error}");
        assert!(error.contains("the references differ"), "{error}");
    }
    assert_eq!(call(initialize), Ok(0), "without a dialog service");
    assert_eq!(call(initialize), Ok(ALREADY_INITIALIZED));
    assert_eq!(call(update), Ok(1));
    assert_eq!(call(result), Ok(NOT_FINISHED));
    assert_eq!(ask(&registry, COMMERCE, result, 0), Ok(0x80b8_000d));
    // it leaves the service to the others
    assert_eq!(
        ask(&registry, "libSceCommonDialog", "uoUpLGNkygk", 0),
        Ok(0)
    );
    let invitation = |nid: &str| ask(&registry, INVITATION, nid, 0);
    assert_eq!(invitation(INVITATION_CALLS[0]), Ok(0));
    assert_eq!(call(terminate), Ok(0));
    assert_eq!(call(update), Ok(0));
    assert_eq!(invitation(INVITATION_CALLS[2]), Ok(1), "still started");
    assert_eq!(
        ask(&registry, "libSceMsgDialog", MSG_INITIALIZE, 0),
        Ok(BUSY)
    );
}

/// Nothing can show these dialogs, so their opens are left failing by name (the commerce
/// dialog's open is registered and stops by name: `ps5_dialog_queries.rs`).
#[test]
fn the_opens_are_not_registered() {
    let registry = fixture_registry();
    for (library, nid) in [(INVITATION, "0zU0G+wiVLA"), (INVITATION, "sAxbHhAWMXM")] {
        assert!(!registry.contains(library, nid), "{library} {nid}");
    }
    assert!(registry.contains(COMMERCE, "DfSCDRA3EjY"));
}
