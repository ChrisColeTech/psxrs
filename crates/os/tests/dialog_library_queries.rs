#![allow(clippy::expect_used)]

mod support;

use os::{Backend, Call, Registry};
use support::{QueryArgs, fixture_memory, fixture_registry, query, vec_memory};

/// The refusal a call stops with, as text.
fn stop(registry: &Registry, module: &str, nid: &str, integers: Vec<u64>) -> String {
    let args = QueryArgs {
        integers,
        memory: fixture_memory(16),
    };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module,
        nid,
        caller: 0x4000,
        args: &args,
    };
    registry.call(call).expect_err("the call stops").to_string()
}

/// A dialog library is started over the dialog service, which one library holds at a time;
/// with no dialog ever running, the calls on a dialog answer that; an open stops by name.
#[test]
fn message_and_save_dialogs_start_and_end_but_show_nothing() {
    const MSG: &str = "libSceMsgDialog";
    const SAVE: &str = "libSceSaveDataDialog";
    const NOT_RUNNING: u64 = 0x80b8_000b;
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let call = |module: &str, nid: &str, integers: Vec<u64>| {
        query(&registry, module, nid, integers, &memory)
    };
    // (initialize, terminate, open, update status, close, progress bar, result)
    let msg = [
        "lDqxaY1UbEo",
        "ePw-kqZmelo",
        "b06Hh0DPEaE",
        "6fIC3XKt2k0",
        "HTrcDKlFKuM",
        "wTpfglkmv34",
        "Lr8ovHH9l6A",
    ];
    let save = [
        "s9e3+YpRnzw",
        "YuH2FA7azqQ",
        "4tPhsP6FpDI",
        "KK3Bdg1RWK0",
        "fH46Lag88XY",
        "hay1CfTmLyA",
        "yEiJ-qqr6Cg",
    ];
    assert_eq!(call(MSG, msg[0], vec![]), 0x80b8_0001, "no dialog service");
    assert_eq!(call("libSceCommonDialog", "uoUpLGNkygk", vec![]), 0);
    assert_eq!(call(MSG, msg[3], vec![]), 0);
    assert_eq!(call(MSG, msg[1], vec![]), 0x80b8_0003);
    assert_eq!(call(MSG, msg[2], vec![0x1000]), 0x80b8_0006);
    assert_eq!(call(MSG, msg[0], vec![]), 0);
    assert_eq!(call(MSG, msg[0], vec![]), 0x80b8_0004);
    assert_eq!(call(MSG, msg[3], vec![]), 1);
    // The service is held by the message dialog.
    assert_eq!(call(SAVE, save[0], vec![]), 0x80b8_0008);
    assert_eq!(call(SAVE, save[3], vec![]), 0);
    assert_eq!(call(MSG, msg[2], vec![0]), 0x80b8_000d);
    assert_eq!(call(MSG, msg[4], vec![]), NOT_RUNNING);
    assert_eq!(call(MSG, msg[5], vec![0, 50]), NOT_RUNNING);
    assert_eq!(call(MSG, msg[6], vec![0x1000]), 0x80b8_0005);
    let stopped = stop(&registry, MSG, msg[2], vec![0x1000]);
    assert!(stopped.contains("sceMsgDialogOpen"), "{stopped}");
    assert!(stopped.contains("no surface"), "{stopped}");
    assert_eq!(call(MSG, msg[3], vec![]), 1, "the open started nothing");
    assert_eq!(call(MSG, msg[1], vec![]), 0);
    assert_eq!(call(MSG, msg[3], vec![]), 0);

    assert_eq!(call(SAVE, save[0], vec![]), 0);
    assert_eq!(call(SAVE, save[3], vec![]), 1);
    assert_eq!(call(MSG, msg[0], vec![]), 0x80b8_0008);
    assert_eq!(call(SAVE, "en7gNVnh878", vec![]), 1);
    assert_eq!(call(SAVE, save[4], vec![0]), NOT_RUNNING);
    assert_eq!(call(SAVE, save[5], vec![0, 50]), NOT_RUNNING);
    assert_eq!(call(SAVE, save[6], vec![0x1000]), 0x80b8_0005);
    let stopped = stop(&registry, SAVE, save[2], vec![0x1000]);
    assert!(stopped.contains("sceSaveDataDialogOpen"), "{stopped}");
    assert_eq!(call(SAVE, save[1], vec![]), 0);
    assert_eq!(call(SAVE, save[1], vec![]), 0x80b8_0003);
    assert!(memory.lock().expect("memory").iter().all(|byte| *byte == 0));
}

/// Each library's status follows its start and end, and not the other's; an open that stops
/// changes nothing.
#[test]
fn a_dialogs_status_is_the_one_its_update_answers() {
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let call = |module: &str, nid: &str| query(&registry, module, nid, vec![], &memory);
    assert_eq!(call("libSceCommonDialog", "uoUpLGNkygk"), 0);
    // (library, initialize, terminate, open, update status, get status)
    let libraries = [
        (
            "libSceMsgDialog",
            ["lDqxaY1UbEo", "ePw-kqZmelo", "b06Hh0DPEaE"],
            ["6fIC3XKt2k0", "CWVW78Qc3fI"],
        ),
        (
            "libSceSaveDataDialog",
            ["s9e3+YpRnzw", "YuH2FA7azqQ", "4tPhsP6FpDI"],
            ["KK3Bdg1RWK0", "ERKzksauAJA"],
        ),
    ];
    let statuses = || {
        libraries.map(|(library, _, [update, get])| {
            assert_eq!(call(library, update), call(library, get), "{library}");
            call(library, get)
        })
    };
    assert_eq!(statuses(), [0, 0]);
    for (index, (library, [initialize, terminate, open], _)) in libraries.iter().enumerate() {
        let mut started = [0, 0];
        started[index] = 1;
        assert_eq!(call(library, initialize), 0);
        assert_eq!(statuses(), started);
        stop(&registry, library, open, vec![0x1000]);
        assert_eq!(statuses(), started, "an open that stops");
        assert_eq!(call(library, terminate), 0);
        assert_eq!(statuses(), [0, 0]);
    }
}

/// The error dialog checks its state, then its 16-byte parameter, and stops naming the
/// error it was asked to show.
#[test]
fn the_error_dialog_starts_and_ends_and_names_the_error_it_cannot_show() {
    const LIB: &str = "libSceErrorDialog";
    const INIT: &str = "I88KChlynSs";
    const TERM: &str = "9XAxK2PMwk8";
    const OPEN: &str = "M2ZF-ClLhgY";
    const INVALID_STATE: u64 = 0x80ed_0005;
    let registry = fixture_registry();
    let memory = fixture_memory(32);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, LIB, nid, integers, &memory);
    assert_eq!(call(TERM, vec![]), 0x80ed_0001);
    assert_eq!(call(OPEN, vec![0x1000]), INVALID_STATE);
    assert_eq!(call("t2FvHRXzgqk", vec![]), 0);
    assert_eq!(call(INIT, vec![]), 0);
    assert_eq!(call(INIT, vec![]), 0x80ed_0002);
    assert_eq!(call("WWiGuh9XfgQ", vec![]), 1);
    assert_eq!(call("t2FvHRXzgqk", vec![]), 1);
    assert_eq!(call("ekXHb1kDBl0", vec![]), INVALID_STATE);
    assert_eq!(call(OPEN, vec![0]), 0x80ed_0003);
    assert_eq!(call(OPEN, vec![0x9000]), 0x80ed_0003);
    // A parameter whose size field is not 16.
    vec_memory::write(&memory, 0x1000, &8u32.to_le_bytes()).expect("size");
    assert_eq!(call(OPEN, vec![0x1000]), 0x80ed_0003);
    vec_memory::write(&memory, 0x1000, &16u32.to_le_bytes()).expect("size");
    vec_memory::write(&memory, 0x1004, &0x8055_0006u32.to_le_bytes()).expect("error");
    let args = QueryArgs {
        integers: vec![0x1000],
        memory: memory.clone(),
    };
    let call_open = Call {
        backend: Backend::Native,
        thread: 1,
        module: LIB,
        nid: OPEN,
        caller: 0x4000,
        args: &args,
    };
    let stopped = registry.call(call_open).expect_err("stops").to_string();
    assert!(stopped.contains("sceErrorDialogOpen"), "{stopped}");
    assert!(stopped.contains("0x80550006"), "{stopped}");
    assert_eq!(call("WWiGuh9XfgQ", vec![]), 1);
    assert_eq!(call(TERM, vec![]), 0);
    assert_eq!(call("t2FvHRXzgqk", vec![]), 0);
}

/// Remote Play is started once over a heap of at least 0x1800 bytes; a prohibition needs
/// the started library.
#[test]
fn remote_play_is_started_and_ended() {
    const LIB: &str = "libSceRemoteplay";
    const INIT: &str = "k1SwgkMSOM8";
    const TERM: &str = "BOwybKVa3Do";
    const PROHIBIT: &str = "mrNh78tBpmg";
    const NOT_INITIALIZED: u64 = 0x80fc_0004;
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, LIB, nid, integers, &memory);
    assert_eq!(call(TERM, vec![]), NOT_INITIALIZED);
    assert_eq!(call(PROHIBIT, vec![]), NOT_INITIALIZED);
    assert_eq!(call(INIT, vec![0x8_03fc_2000, 0x17ff]), 0x80fc_0001);
    assert_eq!(call(PROHIBIT, vec![]), NOT_INITIALIZED);
    // Burst's call.
    assert_eq!(call(INIT, vec![0x8_03fc_2000, 0x1800]), 0);
    assert_eq!(call(INIT, vec![0x8_03fc_2000, 0x1800]), 0x80fc_0003);
    assert_eq!(call(PROHIBIT, vec![]), 0);
    assert_eq!(call(TERM, vec![]), 0);
    assert_eq!(call(TERM, vec![]), NOT_INITIALIZED);
    // Without a heap of the title's the size is not read.
    assert_eq!(call(INIT, vec![0, 0]), 0);
}
